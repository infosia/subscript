//! Block-owned lambda group identities and signatures (compiler.md §293).
use super::*;
use oxc_allocator::CloneIn;

/// An earlier name is checked as an ordinary const capture until forward links are known.
#[derive(Clone)]
pub(crate) struct EarlierRead<'p> {
    pub pos: Pos,
    pub member: Member<'p>,
    pub nested: bool,
    pub decided_result: bool,
    pub rejection_site: RejectionSite,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct LambdaFlow {
    pub narrowed: NarrowingFacts,
    pub finally_ended_narrowing: FinallyEndedFacts,
    pub ended_shared_narrowing: NarrowingFacts,
    pub loop_break_facts: Shared<LoopBreakFacts>,
    pub loop_ended_narrowing: Shared<Vec<loop_narrowing_note::EndedLoopFacts>>,
    pub switch_break_facts: Shared<SwitchBreakFacts>,
    pub loop_depth: u32,
    pub switch_depth: u32,
    pub adoptions: Vec<async_return::Adoption>,
    pub flow_reachable: bool,
}

/// The frame and parameter scope that the lambda decision and body share (§443.1a).
#[derive(Debug, Clone)]
pub(crate) struct LambdaFrame<'p> {
    pub id: hir::LambdaId,
    pub frame: Frame,
    pub parameters: Scope<'p>,
    pub defaults: Option<Vec<hir::Param>>,
    pub origin_start: usize,
    // compiler.md §443.1a: the defaults and body share origin identities.
    // Only the lambda suffix leaves the context.
    pub origins: Option<(Vec<AsyncOrigin>, HashSet<u32>)>,
    pub suspended: Option<Box<LambdaFlow>>,
    pub shadowed: bool,
}

/// The block owns each run and its entry flow (§443.1a).
#[derive(Debug, Clone)]
pub(crate) struct Group<'p> {
    pub members: Vec<Member<'p>>,
    pub flow: Option<Box<LambdaFlow>>,
    pub needs_flow: bool,
    pub origin_start: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct Member<'p> {
    pub source: Rc<ast::ArrowFunctionExpression<'p>>,
    pub name: String,
    pub span: oxc_span::Span,
    pub id: hir::LambdaId,
    pub group: hir::LambdaId,
    pub signature: Option<crate::types::FuncType>,
    pub params: Vec<ParamSig<'p>>,
    pub is_async: bool,
    pub ready: bool,
    pub record: LambdaFrame<'p>,
}

impl<'p> Checker<'p> {
    /// Reserve candidate runs; checked name references select their groups (§293 rule 1).
    pub(super) fn form_lambda_groups(&mut self, statements: &[ast::Statement], fx: &mut FnCtx<'p>) {
        let mut runs = Vec::<Vec<(&ast::BindingIdentifier, &ast::ArrowFunctionExpression)>>::new();
        let mut run = Vec::new();
        for statement in statements {
            let declarations = match statement {
                ast::Statement::VariableDeclaration(v)
                    if v.kind == ast::VariableDeclarationKind::Const =>
                {
                    Some(&v.declarations)
                }
                _ => None,
            };
            if let Some(declarations) = declarations {
                for d in declarations {
                    if let (
                        ast::BindingPattern::BindingIdentifier(binding),
                        Some(ast::Expression::ArrowFunctionExpression(arrow)),
                    ) = (&d.id, d.init.as_ref().map(expr::unparen_expr))
                    {
                        if d.type_annotation.is_none() {
                            run.push((binding.as_ref(), arrow.as_ref()));
                            continue;
                        }
                    }
                    if !run.is_empty() {
                        runs.push(std::mem::take(&mut run));
                    }
                }
            } else if !run.is_empty() {
                runs.push(std::mem::take(&mut run));
            }
        }
        if !run.is_empty() {
            runs.push(run);
        }
        for run in runs {
            let group = hir::LambdaId(self.next_lambda_id);
            let mut members = Vec::new();
            for (binding, arrow) in run {
                let id = hir::LambdaId(self.next_lambda_id);
                self.next_lambda_id += 1;
                // Resolve reserved signatures with the same borrow context as
                // ordinary lambdas, including candidates that remain ungrouped.
                let saved_group_parameters = self.task_group_parameters;
                self.task_group_parameters =
                    !arrow.r#async && !fx.frames.iter().any(|frame| frame.is_generator);
                let mut params: Vec<_> = arrow
                    .params
                    .items
                    .iter()
                    .map(|p| self.resolve_param_pat(p))
                    .collect();
                if let Some(rest) = &arrow.params.rest {
                    self.reject_subset(
                        RejectionSite::RestParameter,
                        "parameter pattern outside the decided surface",
                        self.pos(rest.span),
                    );
                    params.push(ParamSig {
                        annotated: false,
                        name: String::new(),
                        state: TypeState::Rejected,
                        initializer: None,
                        optional: false,
                        has_default: false,
                    });
                }
                self.task_group_parameters = saved_group_parameters;
                let result = arrow
                    .return_type
                    .as_ref()
                    .map(|a| self.resolve_result_type(&a.type_annotation))
                    .or_else(|| match &arrow.body {
                        ast::ArrowFunctionBody::FunctionBody(block)
                            if !expr::lambda::returns_matching(&block.statements, |_| true) =>
                        {
                            Some(if arrow.r#async {
                                Type::async_handle(Type::Void)
                            } else {
                                Type::Void
                            })
                        }
                        _ => None,
                    });
                let signature = result.map(|ret| crate::types::FuncType {
                    params: params.iter().map(|p| p.ty().clone()).collect(),
                    ret,
                    callback_typedef: None,
                });
                members.push(Member {
                    source: Rc::new(arrow.clone_in(self.prog.allocator)),
                    name: binding.name.to_string(),
                    span: arrow.span,
                    id,
                    group,
                    signature,
                    params,
                    is_async: arrow.r#async,
                    ready: false,
                    record: self.lambda_frame(arrow, id, false, fx),
                });
            }
            if let Some(scope) = fx.scopes.last_mut() {
                let spans: Vec<_> = members.iter().map(|member| member.span).collect();
                let index = scope.lambda_runs.len();
                let needs_flow = members.iter().any(|m| {
                    m.params
                        .iter()
                        .any(|p| matches!(p.state, TypeState::Undecided | TypeState::InProgress))
                });
                scope.lambda_runs.push(Group {
                    needs_flow,
                    members,
                    flow: None,
                    origin_start: 0,
                });
                for span in spans {
                    scope.lambda_groups.insert(span, index);
                }
            }
        }
    }

    pub(super) fn prepare_lambda_group(
        &mut self,
        span: oxc_span::Span,
        early: bool,
        fx: &mut FnCtx<'p>,
    ) -> Option<Member<'p>> {
        let scope = fx
            .scopes
            .iter()
            .rposition(|scope| scope.lambda_groups.contains_key(&span))?;
        let group = fx.scopes[scope].lambda_groups[&span];
        if fx.scopes[scope].lambda_runs[group].flow.is_none()
            && fx.scopes[scope].lambda_runs[group].needs_flow
        {
            fx.scopes[scope].lambda_runs[group].origin_start = fx.async_origins.len();
            let flow = self.lambda_flow(fx);
            fx.scopes[scope].lambda_runs[group].flow = Some(Box::new(flow));
        }
        let index = fx.scopes[scope].lambda_runs[group]
            .members
            .iter()
            .position(|member| member.span == span)?;
        let mut member = fx.scopes[scope].lambda_runs[group].members[index].clone();
        if !member.ready
            && member
                .params
                .iter()
                .all(|p| !matches!(p.state, TypeState::Undecided | TypeState::InProgress))
        {
            member.ready = true;
            fx.scopes[scope].lambda_runs[group].members[index] = member.clone();
        }
        if !member.ready && early {
            // compiler.md §443.1a: each member publishes its active decision.
            member.ready = true;
            fx.scopes[scope].lambda_runs[group].members[index].ready = true;
            let reader_flow = self.lambda_flow(fx);
            let group_flow = fx.scopes[scope].lambda_runs[group].flow.as_deref().cloned();
            if let Some(flow) = group_flow {
                self.exit_lambda(flow, fx);
            }
            let removed = fx.scopes[scope + 1..]
                .iter()
                .filter(|s| s.fn_boundary)
                .count();
            let reader_shadowed = fx.shadowed_narrowing_scopes.split_off(&(scope + 1));
            let mut scopes = fx.scopes.split_off(scope + 1);
            let count = fx.frames.len().saturating_sub(removed);
            let mut frames = fx.frames.split_off(count);
            let origin_start = fx.scopes[scope].lambda_runs[group].origin_start;
            let mut reader_origins = fx.async_origins.split_off(origin_start);
            let reader_groups: HashSet<_> = fx
                .group_origins
                .iter()
                .copied()
                .filter(|id| *id as usize >= origin_start)
                .collect();
            fx.group_origins.retain(|id| (*id as usize) < origin_start);
            member.record = self.decide_lambda_parameters(
                &mut member.params,
                member.record.clone(),
                &member.source.params,
                self.pos(member.span),
                false,
                fx,
            );
            fx.async_origins.append(&mut reader_origins);
            fx.group_origins.extend(reader_groups);
            self.exit_lambda(reader_flow, fx);
            fx.frames.append(&mut frames);
            fx.scopes.append(&mut scopes);
            fx.shadowed_narrowing_scopes.extend(reader_shadowed);
            if let Some(signature) = &mut member.signature {
                signature.params = member
                    .params
                    .iter()
                    .map(|param| param.ty().clone())
                    .collect();
            }
            fx.scopes[scope].lambda_runs[group].members[index] = member.clone();
        }
        Some(member)
    }

    pub(super) fn lambda_group_member(
        &self,
        span: oxc_span::Span,
        fx: &FnCtx<'p>,
    ) -> Option<Member<'p>> {
        let scope = fx
            .scopes
            .iter()
            .rev()
            .find(|scope| scope.lambda_groups.contains_key(&span))?;
        scope.lambda_runs[*scope.lambda_groups.get(&span)?]
            .members
            .iter()
            .find(|member| member.span == span)
            .cloned()
    }

    fn group_read(
        &mut self,
        name: &str,
        fx: &mut FnCtx<'p>,
        pos: &Pos,
    ) -> Option<Result<Member<'p>, ()>> {
        let candidate = fx
            .scopes
            .iter()
            .rev()
            .find_map(|scope| {
                if scope.owns(name) {
                    return Some(None);
                }
                scope
                    .group_members
                    .get(name)
                    .map(|member| Some(member.clone()))
            })
            .flatten();
        let candidate =
            candidate.map(|member| self.lambda_group_member(member.span, fx).unwrap_or(member));
        if candidate.as_ref().is_some_and(|member| {
            member.ready
                && member.params.iter().any(|param| {
                    matches!(param.state, TypeState::Undecided | TypeState::InProgress)
                })
        }) {
            self.cycle(pos.clone());
            return Some(Err(()));
        }
        if let Some(member) = candidate.filter(|member| !member.ready) {
            if let Some(decided) = self.prepare_lambda_group(member.span, true, fx) {
                for scope in fx.scopes.iter_mut() {
                    for stored in scope
                        .group_members
                        .values_mut()
                        .filter(|stored| stored.id == decided.id)
                    {
                        *stored = decided.clone();
                    }
                }
            }
        }

        let mut crossed = false;
        for scope in fx.scopes.iter().rev() {
            if scope.owns(name) {
                return None;
            }
            if let Some(stored) = scope.group_members.get(name) {
                let current = self
                    .lambda_group_member(stored.span, fx)
                    .unwrap_or_else(|| stored.clone());
                let member = &current;
                let owner = fx
                    .frames
                    .iter()
                    .rev()
                    .filter_map(|f| f.lambda_id)
                    .find(|id| scope.group_members.values().any(|m| m.id == *id));
                if let Some(owner) = owner.filter(|owner| member.id.0 < owner.0) {
                    let decided_result = member.signature.is_some();
                    let mut member = member.clone();
                    if let Some(local) = fx.scopes.iter().rev().find_map(|s| s.vars.get(name)) {
                        if let Type::Func(signature) = self.apparent_type(&local.ty) {
                            member.signature = Some(*signature);
                        }
                    }
                    let rejection_site = self.pending_capture_site(name, fx);
                    let reads = self.earlier_member_reads.entry(owner).or_default();
                    if !reads.iter().any(|read| read.pos == *pos) {
                        reads.push(EarlierRead {
                            pos: pos.clone(),
                            member,
                            nested: crossed,
                            decided_result,
                            rejection_site,
                        });
                    }
                    return None;
                }
                if crossed {
                    self.reject_subset(
                        self.pending_capture_site(name, fx),
                        format!("`{name}` is read before its declaration in this block"),
                        pos.clone(),
                    );
                    return Some(Err(()));
                }
                if member.signature.is_none()
                    && fx.frames.last().and_then(|f| f.lambda_id) != Some(member.id)
                {
                    self.cycle(pos.clone());
                    return Some(Err(()));
                }
                return Some(Ok(member.clone()));
            }
            crossed |= scope.fn_boundary;
        }
        None
    }

    pub(super) fn check_group_value(
        &mut self,
        name: &str,
        fx: &mut FnCtx<'p>,
        pos: &Pos,
    ) -> Option<hir::Expr> {
        let member = match self.group_read(name, fx, pos)? {
            Ok(member) => member,
            Err(()) => return Some(self.err_expr(pos.clone())),
        };
        let signature = member.signature?;
        Some(hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: hir::ExprKind::LambdaMember(member.id),
            ty: Type::Func(Box::new(signature)),
            pos: pos.clone(),
        })
    }

    pub(super) fn check_group_call(
        &mut self,
        name: &ast::IdentifierReference,
        call: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: &Pos,
    ) -> Option<hir::Expr> {
        let member = match self.group_read(name.name.as_ref(), fx, pos)? {
            Ok(member) => member,
            Err(()) => return Some(self.err_expr(pos.clone())),
        };
        let signature = member.signature?;
        self.mark_user_call(call, false);
        let args = self.check_args_with_arguments(
            RejectionSite::SourceFunctionArgumentCount,
            &member.params,
            &call.arguments,
            fx,
            pos,
            name.name.as_ref(),
            None,
            false,
        );
        let defaults = (call.arguments.len() < member.params.len())
            .then_some(hir::LambdaDefaults { id: member.id });
        let value = hir::Expr {
            source_end: 0,
            pending_work: None,
            ty: signature.ret.clone(),
            kind: hir::ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: hir::Callee::LambdaSelf {
                    name: std::sync::Arc::new(member.name.clone()),
                    id: member.id,
                    signature,
                    is_async: member.is_async,
                    defaults,
                },
                args,
            },
            pos: pos.clone(),
        };
        Some(self.track_async_call_result(value, fx))
    }
}

pub(super) fn members(module: &hir::Module) -> HashMap<hir::LambdaId, &hir::Expr> {
    fn visit<'a>(child: hir::HirChild<'a>, out: &mut HashMap<hir::LambdaId, &'a hir::Expr>) {
        let children = match child {
            hir::HirChild::Expr(e) => {
                if let hir::ExprKind::Lambda {
                    id, group: Some(_), ..
                } = e.kind
                {
                    out.insert(id, e);
                }
                e.children()
            }
            hir::HirChild::Stmt(s) => s.children(),
        };
        for child in children {
            visit(child, out);
        }
    }
    let mut out = HashMap::new();
    for owner in module.expression_owners() {
        match owner {
            hir::ExpressionOwner::Expr(e) => visit(hir::HirChild::Expr(e), &mut out),
            hir::ExpressionOwner::Body { statements, .. } => {
                for s in statements {
                    visit(hir::HirChild::Stmt(s), &mut out);
                }
            }
        }
    }
    out
}

/// All members carry the capture union and ownership of their group (§293 rules 4 and 5).
fn normalizer(
    members: HashMap<hir::LambdaId, &hir::Expr>,
) -> impl Fn(hir::HirChildMut<'_>) + use<> {
    let identities = linked_groups(&members);
    let mut groups: HashMap<hir::LambdaId, (Vec<hir::Capture>, bool)> = HashMap::new();
    let mut ordered: Vec<_> = members.into_iter().collect();
    ordered.sort_by_key(|(id, _)| id.0);
    for (id, e) in ordered {
        if let hir::ExprKind::Lambda {
            captures,
            owns_environment,
            ..
        } = &e.kind
        {
            let Some(group) = identities.get(&id).copied().flatten() else {
                continue;
            };
            let (union, owned) = groups.entry(group).or_default();
            *owned |= owns_environment;
            for capture in captures {
                if let Some(existing) = union.iter_mut().find(|c| c.name == capture.name) {
                    // compiler.md §387 rule 3: each member forwards the same address.
                    existing.by_reference |= capture.by_reference;
                } else {
                    union.push(capture.clone());
                }
            }
        }
    }
    fn patch(
        child: hir::HirChildMut<'_>,
        groups: &HashMap<hir::LambdaId, (Vec<hir::Capture>, bool)>,
        identities: &HashMap<hir::LambdaId, Option<hir::LambdaId>>,
    ) {
        let children = match child {
            hir::HirChildMut::Expr(e) => {
                if let hir::ExprKind::Lambda {
                    id,
                    group,
                    captures,
                    owns_environment,
                    ..
                } = &mut e.kind
                {
                    if let Some(identity) = identities.get(id) {
                        *group = *identity;
                    }
                    if let Some((union, owned)) = group.and_then(|group| groups.get(&group)) {
                        // compiler.md §387 rules 6 and 7: call effects use write sets.
                        // `writes` records only a write site in this member.
                        *captures = union
                            .iter()
                            .map(|capture| {
                                let mut forwarded = capture.clone();
                                forwarded.writes = captures
                                    .iter()
                                    .any(|own| own.name == capture.name && own.writes);
                                forwarded
                            })
                            .collect();
                        *owns_environment = *owned;
                    }
                }
                e.children_mut()
            }
            hir::HirChildMut::Stmt(s) => s.children_mut(),
        };
        for child in children {
            patch(child, groups, identities);
        }
    }
    move |child| patch(child, &groups, &identities)
}

/// Resolve candidate runs from checked name references before capture or ownership propagation (§293 rule 1).
fn linked_groups(
    members: &HashMap<hir::LambdaId, &hir::Expr>,
) -> HashMap<hir::LambdaId, Option<hir::LambdaId>> {
    fn reads(child: hir::HirChild<'_>, visit: &mut impl FnMut(hir::LambdaId, bool)) {
        let children = match child {
            hir::HirChild::Expr(e) => {
                match &e.kind {
                    hir::ExprKind::Lambda { .. } => return,
                    hir::ExprKind::LambdaMember(id) => visit(*id, true),
                    hir::ExprKind::Call {
                        callee: hir::Callee::LambdaSelf { id, .. },
                        ..
                    } => visit(*id, false),
                    _ => {}
                }
                e.children()
            }
            hir::HirChild::Stmt(s) => s.children(),
        };
        for child in children {
            reads(child, visit);
        }
    }
    let mut links: HashMap<hir::LambdaId, Vec<hir::LambdaId>> = HashMap::new();
    for (&id, expr) in members {
        let hir::ExprKind::Lambda { group, .. } = expr.kind else {
            continue;
        };
        for child in expr.children() {
            reads(child, &mut |target, value| {
                if target.0 < id.0 || (target == id && !value) {
                    return;
                }
                if members.get(&target).is_some_and(|peer| {
                    matches!(peer.kind, hir::ExprKind::Lambda { group: peer_group, .. } if peer_group == group)
                }) {
                    links.entry(id).or_default().push(target);
                    links.entry(target).or_default().push(id);
                }
            });
        }
    }
    let mut identities: HashMap<_, _> = members.keys().map(|&id| (id, None)).collect();
    let mut seen = HashSet::new();
    for &id in links.keys() {
        let mut component = Vec::new();
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            if seen.insert(id) {
                component.push(id);
                pending.extend(&links[&id]);
            }
        }
        if let Some(&group) = component.iter().min_by_key(|id| id.0) {
            for member in component {
                identities.insert(member, Some(group));
            }
        }
    }
    identities
}

/// Forward links decide whether an earlier const read is a group operation (§293 rules 1–3).
pub(super) fn resolve_earlier_reads(
    module: &mut hir::Module,
    reads: &HashMap<hir::LambdaId, Vec<EarlierRead>>,
) -> Vec<Diagnostic> {
    let identities = linked_groups(&members(module));
    let mut diagnostics = Vec::new();
    for owner in module.expression_owners_mut() {
        let roots = match owner {
            hir::ExpressionOwnerMut::Expr(e) => vec![hir::HirChildMut::Expr(e)],
            hir::ExpressionOwnerMut::Body(body) => {
                body.iter_mut().map(hir::HirChildMut::Stmt).collect()
            }
        };
        diagnostics.extend(resolve_reads(&identities, reads, roots));
    }
    diagnostics
}

fn resolve_reads<'a>(
    identities: &HashMap<hir::LambdaId, Option<hir::LambdaId>>,
    reads: &HashMap<hir::LambdaId, Vec<EarlierRead>>,
    roots: impl IntoIterator<Item = hir::HirChildMut<'a>>,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut grouped = HashMap::new();
    for (owner, references) in reads {
        let Some(Some(group)) = identities.get(owner) else {
            continue;
        };
        let references: Vec<_> = references
            .iter()
            .filter(|read| identities.get(&read.member.id) == Some(&Some(*group)))
            .collect();
        grouped.insert(*owner, references);
    }
    fn patch(
        child: hir::HirChildMut<'_>,
        owner: Option<hir::LambdaId>,
        grouped: &HashMap<hir::LambdaId, Vec<&EarlierRead>>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let (children, owner) = match child {
            hir::HirChildMut::Expr(e) => {
                let mut owner = owner;
                if let hir::ExprKind::Lambda { id, captures, .. } = &mut e.kind {
                    owner = Some(*id);
                    if let Some(references) = grouped.get(id) {
                        for read in references {
                            if read.nested {
                                diagnostics.push(diagnostic(
                                    read.rejection_site,
                                    format!(
                                        "`{}` is read before its declaration in this block",
                                        read.member.name
                                    ),
                                    read.pos.clone(),
                                ));
                            } else if !read.decided_result {
                                // §293 rule 6 also applies to a member declared before its caller.
                                diagnostics.push(diagnostic(
                                    RejectionSite::InitializerTypeCycle,
                                    "initializer type depends on its own undecided type",
                                    read.pos.clone(),
                                ));
                            }
                        }
                        captures.retain(|capture| {
                            !references
                                .iter()
                                .any(|read| read.member.name == capture.name)
                        });
                    }
                }
                let references = owner.and_then(|id| grouped.get(&id));
                let reference = |pos: &Pos| {
                    references.and_then(|reads| reads.iter().find(|read| read.pos == *pos))
                };
                match &mut e.kind {
                    hir::ExprKind::Local(..) => {
                        if let Some(read) = reference(&e.pos) {
                            e.kind = hir::ExprKind::LambdaMember(read.member.id);
                        }
                    }
                    hir::ExprKind::Call { callee, .. } => {
                        let value = match callee {
                            hir::Callee::Value(value) | hir::Callee::NamedLambda { value, .. } => {
                                Some(value)
                            }
                            _ => None,
                        };
                        if let Some(read) = value.and_then(|value| reference(&value.pos)) {
                            if let Some(signature) = &read.member.signature {
                                *callee = hir::Callee::LambdaSelf {
                                    name: std::sync::Arc::new(read.member.name.clone()),
                                    id: read.member.id,
                                    signature: signature.clone(),
                                    is_async: read.member.is_async,
                                    defaults: callee.lambda_defaults().cloned(),
                                };
                            }
                        }
                    }
                    _ => {}
                }
                (e.children_mut(), owner)
            }
            hir::HirChildMut::Stmt(s) => (s.children_mut(), owner),
        };
        for child in children {
            patch(child, owner, grouped, diagnostics);
        }
    }
    for child in roots {
        patch(child, None, &grouped, &mut diagnostics);
    }
    diagnostics
}

pub(super) fn normalize(module: &mut hir::Module) {
    let patch = normalizer(members(module));
    for owner in module.expression_owners_mut() {
        match owner {
            hir::ExpressionOwnerMut::Expr(e) => patch(hir::HirChildMut::Expr(e)),
            hir::ExpressionOwnerMut::Body(body) => {
                for s in body {
                    patch(hir::HirChildMut::Stmt(s));
                }
            }
        }
    }
}

pub(super) fn normalize_body(
    body: &mut [hir::Stmt],
    reads: &HashMap<hir::LambdaId, Vec<EarlierRead>>,
) -> Vec<Diagnostic> {
    fn visit<'a>(child: hir::HirChild<'a>, members: &mut HashMap<hir::LambdaId, &'a hir::Expr>) {
        let children = match child {
            hir::HirChild::Expr(e) => {
                if let hir::ExprKind::Lambda {
                    id, group: Some(_), ..
                } = e.kind
                {
                    members.insert(id, e);
                }
                e.children()
            }
            hir::HirChild::Stmt(s) => s.children(),
        };
        for child in children {
            visit(child, members);
        }
    }
    let mut members = HashMap::new();
    for s in body.iter() {
        visit(hir::HirChild::Stmt(s), &mut members);
    }
    let identities = linked_groups(&members);
    drop(members);
    let diagnostics = resolve_reads(
        &identities,
        reads,
        body.iter_mut().map(hir::HirChildMut::Stmt),
    );
    let mut members = HashMap::new();
    for s in body.iter() {
        visit(hir::HirChild::Stmt(s), &mut members);
    }
    let patch = normalizer(members);
    for s in body {
        patch(hir::HirChildMut::Stmt(s));
    }
    diagnostics
}
