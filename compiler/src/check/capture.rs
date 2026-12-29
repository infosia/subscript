//! Whole-program capture and parameter escape facts (compiler.md §118).
use crate::check::rejection::{diagnostic, RejectionSite};
use crate::hir::{self, ArrFn, Callee, Expr, ExprKind as E, HirChild, MapFn, SetFn, Stmt};
use crate::{Diagnostic, Type};
use std::collections::{BTreeSet, HashMap, HashSet};

mod blocks;
#[cfg(test)]
pub(super) use blocks::ARRAY_ELEMENT_EXAMPLES;

type Env = super::Shared<HashMap<String, usize>>;
struct Analysis<'a> {
    lambda_parameters: Option<(hir::LambdaId, &'a [hir::Param])>,
    module: &'a hir::Module,
    lookup: hir::FunctionLookup<'a>,
    labels: HashMap<hir::Symbol, String>,
    members: HashMap<hir::LambdaId, &'a Expr>,
    facts: Vec<bool>,
    bindings: HashMap<usize, usize>,
    equations: Vec<(usize, &'a Expr)>,
    escapes: Vec<(String, &'a Expr)>,
    /// Each parameter default: its result leaves its default helper.
    default_results: Vec<&'a Expr>,
    parameters: Vec<(usize, &'a hir::Param)>,
    calls: Vec<(String, &'a hir::Param, &'a Expr)>,
    escaping: HashMap<usize, hir::EscapeKind>,
    capture_bindings: HashMap<usize, Vec<usize>>,
    async_receivers: Vec<&'a crate::Pos>,
    infer: bool,
    c_boundary: bool,
    block: usize,
    block_parents: Vec<Option<usize>>,
    locals: Vec<blocks::Local<'a>>,
    counted_capture: bool,
    block_equations: Vec<usize>,
    capture_blocks: Vec<BTreeSet<usize>>,
    /// The bindings that an enclosing lambda captures by reference.
    reference_captures: Vec<usize>,
}
impl<'a> Analysis<'a> {
    fn carries(&self, t: &Type) -> bool {
        self.module.carries_capture(t)
    }
    fn bind(&mut self, env: &mut Env, name: &'a str, initial: bool) -> usize {
        let id = self.facts.len();
        self.facts.push(initial);
        self.locals.push(blocks::Local {
            name,
            block: self.block,
            counted: false,
            initializer: None,
            array_element: None,
        });
        env.insert(name.into(), id);
        id
    }
    fn params(&mut self, params: &'a [hir::Param], env: &mut Env) {
        for p in params {
            let id = self.bind(env, &p.name, self.carries(&p.ty));
            self.parameters.push((id, p));
        }
        for p in params {
            if let Some(default) = &p.default {
                self.expr(default, env);
                // compiler.md §371 rule 5a: a default runs in a function of its
                // own, so a lambda written in it that reaches its result owns
                // its environment. The default stays an assignment (§118 rule 4a).
                self.default_results.push(default);
                if let Some(id) = env.get(&p.name) {
                    self.equations.push((*id, default));
                }
            }
        }
    }
    fn sequence(&mut self, body: &'a [Stmt], env: &mut Env) {
        for s in body {
            self.stmt(s, env);
        }
    }
    fn stmt(&mut self, s: &'a Stmt, env: &mut Env) {
        match s {
            Stmt::Let { name, init, .. } => {
                self.expr(init, env);
                let id = self.bind(env, name, false);
                self.locals[id].initializer = Some(init);
                // compiler.md §371 rule 4: a captured `let` is unassigned, so
                // its initializer is its value, as the one of a `const` is.
                self.locals[id].array_element =
                    array_index_source(init).map(|array| blocks::ArrayElement {
                        array,
                        for_of: false,
                    });
                self.equations.push((id, init));
            }
            Stmt::Return { value: Some(v), .. } => {
                self.escapes.push(("return".to_owned(), v));
                self.expr(v, env);
            }
            Stmt::Block(body) => self.scoped_sequence(body, &mut env.clone()),
            // A using scope ends with its source block; it adds no lexical block.
            Stmt::Using {
                body,
                finalizer,
                bindings: _,
                pos: _,
            } => {
                self.sequence(body, &mut env.clone());
                if let Some(finalizer) = finalizer {
                    self.sequence(finalizer, &mut env.clone());
                }
            }
            Stmt::If {
                cond,
                then,
                els,
                pos: _,
            } => {
                self.expr(cond, env);
                self.scoped_sequence(then, &mut env.clone());
                if let Some(body) = els {
                    self.scoped_sequence(body, &mut env.clone());
                }
            }
            Stmt::While { cond, body, pos: _ } => {
                self.expr(cond, env);
                self.scoped_sequence(body, &mut env.clone());
            }
            Stmt::DoWhile { body, cond, pos: _ } => {
                self.scoped_sequence(body, &mut env.clone());
                self.expr(cond, env);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
                pos: _,
            } => {
                let parent = self.enter_block();
                let mut scope = env.clone();
                if let Some(s) = init {
                    self.stmt(s, &mut scope);
                }
                if let Some(e) = cond {
                    self.expr(e, &scope);
                }
                self.scoped_sequence(body, &mut scope.clone());
                self.scoped_sequence(step, &mut scope.clone());
                self.block = parent;
            }
            Stmt::ForOf {
                name,
                subject,
                ty,
                body,
                kind: _,
                pos: _,
            }
            | Stmt::GeneratorForOf {
                name,
                subject,
                ty,
                body,
                mutable: _,
                pos: _,
            } => {
                self.expr(subject, env);
                let mut scope = env.clone();
                let parent = self.enter_block();
                let id = self.bind(&mut scope, name, false);
                if let Stmt::ForOf { kind, .. } = s {
                    let array = match kind {
                        // The dynamic-array subject is a checker-generated binding (§331 rule 2).
                        hir::ForOfKind::ArrayValues => self
                            .bindings
                            .get(&(subject as *const Expr as usize))
                            .and_then(|id| self.locals[*id].initializer),
                        hir::ForOfKind::FixedArrayValues => Some(subject),
                        _ => None,
                    };
                    self.locals[id].array_element = array.map(|array| blocks::ArrayElement {
                        array,
                        for_of: true,
                    });
                }
                if self.carries(ty) {
                    self.equations.push((id, subject));
                }
                self.sequence(body, &mut scope);
                self.block = parent;
            }
            Stmt::Switch {
                disc,
                cases,
                pos: _,
            } => {
                self.expr(disc, env);
                let parent = self.enter_block();
                let mut scope = env.clone();
                for c in cases {
                    if let Some(t) = &c.test {
                        self.expr(t, &scope);
                    }
                    self.sequence(&c.body, &mut scope);
                }
                self.block = parent;
            }
            Stmt::Try {
                body,
                binding,
                handler,
                pos: _,
            } => {
                self.scoped_sequence(body, &mut env.clone());
                let parent = self.enter_block();
                let mut scope = env.clone();
                if let Some((name, ty)) = binding {
                    self.bind(&mut scope, name, self.carries(ty));
                }
                self.sequence(handler, &mut scope);
                self.block = parent;
            }
            _ => {
                for child in s.children() {
                    self.child(child, env);
                }
            }
        }
    }
    fn child(&mut self, child: HirChild<'a>, env: &Env) {
        match child {
            HirChild::Expr(e) => self.expr(e, env),
            HirChild::Stmt(s) => self.stmt(s, &mut env.clone()),
        }
    }
    fn expr(&mut self, e: &'a Expr, env: &Env) {
        if let E::Prefix { statements, value } = &e.kind {
            let mut inner = env.clone();
            let parent = self.enter_block();
            self.sequence(statements, &mut inner);
            self.expr(value, &inner);
            self.block = parent;
            return;
        }
        match &e.kind {
            E::Local(name, _, _) => {
                if let Some(id) = env.get(name) {
                    self.bindings.insert(e as *const Expr as usize, *id);
                }
            }
            E::Lambda {
                id,
                params,
                body,
                captures,
                is_async,
                owns_environment,
                ..
            } => {
                if *owns_environment {
                    // A heap field cannot retain a borrowed synchronous environment (§118).
                    let kind = if *is_async {
                        "owned async environment"
                    } else {
                        "owned callback environment"
                    };
                    self.escapes.push((kind.into(), e));
                }
                if *is_async && captures.iter().any(|capture| capture.name == "this") {
                    self.async_receivers.push(&e.pos);
                }
                for capture in captures {
                    if let Some(id) = env.get(&capture.name) {
                        if !*owns_environment && capture.ty.counted_type().is_some() {
                            self.locals[*id].counted = true;
                            self.counted_capture = true;
                        }
                    }
                }
                self.capture_bindings.insert(
                    e as *const Expr as usize,
                    captures
                        .iter()
                        .filter_map(|c| env.get(&c.name).copied())
                        .collect(),
                );
                let mut scope = env.clone();
                let parent = self.enter_block();
                let saved = self.lambda_parameters.replace((*id, params));
                let references = self.reference_captures.len();
                self.reference_captures.extend(
                    captures
                        .iter()
                        .filter(|capture| capture.by_reference)
                        .filter_map(|capture| env.get(&capture.name).copied()),
                );
                self.params(params, &mut scope);
                self.sequence(body, &mut scope);
                self.reference_captures.truncate(references);
                self.lambda_parameters = saved;
                self.block = parent;
                return;
            }
            E::Assign { target, value, .. } => match &target.kind {
                E::Local(name, _, _) => {
                    if let Some(id) = env.get(name) {
                        self.equations.push((*id, value));
                        // compiler.md §374 rule 14: a store through a capture
                        // by reference is a store to another frame.
                        if self.reference_captures.contains(id) {
                            self.escapes
                                .push(("store through a capture by reference".to_owned(), value));
                        }
                    }
                }
                E::Global(_, _) => self.escapes.push(("global store".to_owned(), value)),
                E::Field { .. } => self.escapes.push(("field store".to_owned(), value)),
                E::Index { .. } => self.escapes.push(("element store".to_owned(), value)),
                _ => {}
            },
            E::Yield(Some(v)) => self.escapes.push(("yield".to_owned(), v)),
            E::ArrayLit(values) => {
                for v in values {
                    self.escapes.push(("array literal".to_owned(), v));
                }
            }
            E::ArraySpreadLit(values) => {
                for v in values {
                    self.escapes.push(("array literal".to_owned(), &v.expr));
                }
            }
            E::DescriptorLit { fields, .. } => {
                for v in fields.iter().flatten() {
                    self.escapes.push(("field literal".to_owned(), v));
                }
            }
            E::New { class, args } if self.module.classes[class.0].is_boundary => {
                for v in args {
                    self.escapes.push(("aggregate constructor".to_owned(), v));
                }
            }
            E::AsyncHandleCreate { args, .. } => {
                // An owning lambda reports its own escape at its position.
                for v in args.iter().filter(|v| {
                    !matches!(
                        v.kind,
                        E::Lambda {
                            owns_environment: true,
                            ..
                        }
                    )
                }) {
                    self.escapes.push(("held async argument".to_owned(), v));
                }
            }
            E::Call { callee, args, .. } => match callee {
                Callee::Foreign(_) => {
                    for v in args {
                        self.escapes.push(("C callback".to_owned(), v));
                    }
                }
                Callee::Arr(ArrFn::Fill | ArrFn::Unshift) => {
                    if let Some(v) = args.get(1) {
                        self.escapes.push(("array store".to_owned(), v));
                    }
                }
                Callee::Map(MapFn::Set) => {
                    for v in args.iter().skip(1) {
                        self.escapes.push(("Map store".to_owned(), v));
                    }
                }
                Callee::Set(SetFn::Add) => {
                    if let Some(v) = args.get(1) {
                        self.escapes.push(("Set store".to_owned(), v));
                    }
                }
                Callee::Method { recv, name }
                    if matches!(recv.ty, Type::Array(_)) && name.full_text() == "push" =>
                {
                    for v in args {
                        self.escapes.push(("array push".to_owned(), v));
                    }
                }
                _ => {}
            },
            _ => {}
        }
        match &e.kind {
            E::Call { callee, args, .. } => {
                if let Some(f) = self.function(callee) {
                    self.call(
                        &match callee {
                            Callee::Method { recv, name } => {
                                format!(
                                    "{}.{}",
                                    type_name(self.module, &recv.ty),
                                    name.source_name()
                                )
                            }
                            _ => self
                                .labels
                                .get(&f.symbol)
                                .cloned()
                                .unwrap_or_else(|| f.symbol.source_name()),
                        },
                        &f.params,
                        args,
                    );
                } else if let Callee::LambdaSelf { id, .. } = callee {
                    if let Some(E::Lambda { params, .. }) = self.members.get(id).map(|e| &e.kind) {
                        self.call("group call", params, args);
                    } else if let Some((lambda, params)) = self.lambda_parameters {
                        if lambda == *id {
                            self.call("self-call", params, args);
                        }
                    }
                } else if let Callee::Value(value) | Callee::NamedLambda { value, .. } = callee {
                    for (index, arg) in args.iter().enumerate() {
                        self.escapes.push((
                            format!(
                                "indirect call argument to {} parameter #{}",
                                value_name(self.module, &self.labels, value),
                                index + 1
                            ),
                            arg,
                        ));
                    }
                }
            }
            E::New { class, args } => {
                if let Some(f) = &self.module.classes[class.0].ctor {
                    self.call(
                        &format!("{} constructor", self.module.classes[class.0].name),
                        &f.params,
                        args,
                    );
                }
            }
            E::AsyncCall { callee, args } | E::AsyncHandleCreate { callee, args, .. } => {
                let f = match callee {
                    hir::AsyncCallee::Function(name) => self.lookup.function(name),
                    hir::AsyncCallee::Method { class, name, .. } => {
                        self.lookup.method(&Type::Class(*class), name)
                    }
                };
                if let Some(f) = f {
                    self.call(
                        &match callee {
                            hir::AsyncCallee::Method { class, name, .. } => {
                                super::identity::class_member_label(
                                    &self.module.classes,
                                    &self.module.classes[class.0],
                                    name.full_text(),
                                )
                            }
                            _ => self
                                .labels
                                .get(&f.symbol)
                                .cloned()
                                .unwrap_or_else(|| f.symbol.source_name()),
                        },
                        &f.params,
                        args,
                    );
                }
            }
            _ => {}
        }
        for child in e.children() {
            self.child(child, env);
        }
    }
    fn function(&self, callee: &Callee) -> Option<&'a hir::Function> {
        match callee {
            Callee::Func(name) => self.lookup.function(name),
            Callee::Method { recv, name } => self.lookup.method(&recv.ty, name),
            _ => None,
        }
    }
    fn call(&mut self, name: &str, params: &'a [hir::Param], args: &'a [Expr]) {
        for (p, arg) in params.iter().zip(args) {
            if self.carries(&p.ty) {
                self.calls.push((name.to_owned(), p, arg));
            }
        }
    }
    // Join all assignments before any boundary reads a local fact.
    fn solve(&mut self) {
        loop {
            let mut changed = false;
            for (id, e) in &self.equations {
                if !self.facts[*id] && self.fact(e) {
                    self.facts[*id] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }
    // Trace each parameter independently, then close call edges to a fixed point.
    fn infer_parameters(&mut self) {
        self.infer = true;
        loop {
            let mut changed = false;
            for index in 0..self.parameters.len() {
                let (id, p) = self.parameters[index];
                let key = p as *const hir::Param as usize;
                if !self.carries(&p.ty) {
                    continue;
                }
                self.facts.fill(false);
                self.facts[id] = true;
                self.solve();
                let mut kind = hir::EscapeKind::None;
                for (boundary, e) in &self.escapes {
                    if self.fact(e) {
                        kind = kind.max(destination(boundary));
                    }
                }
                for (_, p, e) in &self.calls {
                    if self.fact(e) {
                        kind = kind.max(
                            self.escaping
                                .get(&(*p as *const hir::Param as usize))
                                .copied()
                                .unwrap_or_default(),
                        );
                    }
                }
                if kind > self.escaping.get(&key).copied().unwrap_or_default() {
                    self.escaping.insert(key, kind);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        self.infer = false;
        self.facts.fill(false);
        for (id, p) in &self.parameters {
            self.facts[*id] = self.carries(&p.ty)
                && !self
                    .escaping
                    .contains_key(&(*p as *const hir::Param as usize));
        }
    }
    fn generator(&self, callee: &Callee) -> bool {
        self.function(callee).is_some_and(|f| f.is_generator)
    }
    fn fact(&self, e: &Expr) -> bool {
        if !self.carries(&e.ty) {
            return false;
        }
        match &e.kind {
            E::LambdaMember(id) => self.members.get(id).is_some_and(|member| self.fact(member)),
            E::Local(..) => self
                .bindings
                .get(&(e as *const Expr as usize))
                .map_or(!self.infer, |id| self.facts[*id]),
            E::Lambda {
                captures,
                owns_environment,
                ..
            } => {
                if self.infer || (*owns_environment && !self.c_boundary) {
                    self.capture_bindings
                        .get(&(e as *const Expr as usize))
                        .is_some_and(|ids| ids.iter().any(|id| self.facts[*id]))
                } else {
                    !captures.is_empty()
                }
            }
            _ => self
                .flow_inputs(e, |input| self.fact(input))
                .unwrap_or(!self.infer),
        }
    }
    fn finish(mut self) -> (Vec<Diagnostic>, HashMap<usize, hir::EscapeKind>) {
        self.infer_parameters();
        self.solve();
        let mut diagnostics = Vec::new();
        for pos in &self.async_receivers {
            diagnostics.push(super::rejection::async_receiver_diagnostic((*pos).clone()));
        }
        self.c_boundary = true;
        self.solve();
        let c_facts = self.facts.clone();
        self.c_boundary = false;
        self.facts.fill(false);
        for (id, p) in &self.parameters {
            self.facts[*id] = self.carries(&p.ty)
                && !self
                    .escaping
                    .contains_key(&(*p as *const hir::Param as usize));
        }
        self.solve();
        let managed_facts = self.facts.clone();
        for (kind, e) in &self.escapes {
            self.c_boundary = destination(kind) == hir::EscapeKind::CCallback;
            self.facts.clone_from(if self.c_boundary {
                &c_facts
            } else {
                &managed_facts
            });
            if self.fact(e) {
                let d = diagnostic(
                    RejectionSite::CaptureEffectEscapes,
                    format!(
                        "{} may capture at {kind}",
                        value_name(self.module, &self.labels, e)
                    ),
                    e.pos.clone(),
                );
                diagnostics.push(d);
            }
        }
        for (callee, p, e) in &self.calls {
            self.c_boundary = self.escaping.get(&(*p as *const hir::Param as usize))
                == Some(&hir::EscapeKind::CCallback);
            self.facts.clone_from(if self.c_boundary {
                &c_facts
            } else {
                &managed_facts
            });
            if self
                .escaping
                .contains_key(&(*p as *const hir::Param as usize))
                && self.fact(e)
            {
                let d = diagnostic(
                    RejectionSite::CaptureEffectArgument,
                    format!(
                        "call `{callee}` parameter `{}` requires a clean argument; {} may capture",
                        p.name,
                        value_name(self.module, &self.labels, e)
                    ),
                    e.pos.clone(),
                );
                diagnostics.push(d);
            }
        }
        self.c_boundary = false;
        self.facts = managed_facts;
        if !self.block_equations.is_empty() {
            let values = self.solve_blocks();
            self.check_blocks(&values, &mut diagnostics);
        }
        (diagnostics, self.escaping)
    }
}
pub(super) fn check(module: &mut hir::Module) -> Result<(), Vec<Diagnostic>> {
    super::lambda_group::normalize(module);
    analyze(module, true)
}
fn analyze(module: &mut hir::Module, select_ownership: bool) -> Result<(), Vec<Diagnostic>> {
    let mut a = Analysis {
        lambda_parameters: None,
        lookup: hir::FunctionLookup::new(module),
        labels: super::identity::module_declaration_labels(module),
        module,
        members: super::lambda_group::members(module),
        facts: vec![],
        bindings: HashMap::new(),
        equations: vec![],
        escapes: vec![],
        default_results: vec![],
        parameters: vec![],
        calls: vec![],
        escaping: HashMap::new(),
        capture_bindings: HashMap::new(),
        async_receivers: Vec::new(),
        infer: false,
        c_boundary: false,
        block: 0,
        block_parents: vec![None],
        locals: vec![],
        counted_capture: false,
        block_equations: vec![],
        capture_blocks: vec![],
        reference_captures: vec![],
    };
    for e in module.globals.iter().map(|g| &g.init).chain(
        module
            .classes
            .iter()
            .flat_map(|c| c.fields.iter().filter_map(|f| f.init.as_ref())),
    ) {
        let start = a.equations.len();
        a.counted_capture = false;
        a.expr(e, &Env::default());
        a.collect_block_equations(start);
        a.escapes.push(("initializer".to_owned(), e));
    }
    for owner in module.expression_owners() {
        let mut env = Env::default();
        match owner {
            hir::ExpressionOwner::Expr(_) => {}
            hir::ExpressionOwner::Body {
                statements,
                function,
            } => {
                let start = a.equations.len();
                a.counted_capture = false;
                let parent = a.enter_block();
                if let Some(f) = function {
                    a.params(&f.params, &mut env);
                }
                a.sequence(statements, &mut env);
                a.block = parent;
                a.collect_block_equations(start);
            }
        }
    }
    if select_ownership {
        a.infer_parameters();
        let owned = a.owned_values();
        let defaults: HashSet<_> = a
            .default_lambdas()
            .iter()
            .map(|e| *e as *const Expr as usize)
            .collect();
        drop(a);
        for owner in module.expression_owners_mut() {
            match owner {
                hir::ExpressionOwnerMut::Expr(e) => {
                    own_child(hir::HirChildMut::Expr(e), &owned, &defaults)
                }
                hir::ExpressionOwnerMut::Body(body) => {
                    for stmt in body {
                        own_child(hir::HirChildMut::Stmt(stmt), &owned, &defaults);
                    }
                }
            }
        }
        sync_default_copies(module);
        super::lambda_group::normalize(module);
        return analyze(module, false);
    }
    let (diagnostics, escaping) = a.finish();
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    for function in &mut module.functions {
        record_parameters(&mut function.params, &escaping);
    }
    for class in &mut module.classes {
        if let Some(ctor) = &mut class.ctor {
            record_parameters(&mut ctor.params, &escaping);
        }
        for method in &mut class.methods {
            record_parameters(&mut method.params, &escaping);
        }
    }
    for owner in module.expression_owners_mut() {
        match owner {
            hir::ExpressionOwnerMut::Expr(e) => record_child(hir::HirChildMut::Expr(e), &escaping),
            hir::ExpressionOwnerMut::Body(body) => {
                for stmt in body {
                    record_child(hir::HirChildMut::Stmt(stmt), &escaping);
                }
            }
        }
    }
    Ok(())
}

pub(super) fn type_name(m: &hir::Module, t: &Type) -> String {
    match t {
        Type::Class(id) => m.classes[id.0].name.clone(),
        Type::Array(t) => {
            let name = type_name(m, t);
            if matches!(
                t.as_ref(),
                Type::Nullable(_, _) | Type::GenericUnion(_) | Type::Func(_)
            ) {
                format!("({name})[]")
            } else {
                format!("{name}[]")
            }
        }
        Type::FixedArray(t, n) => format!("FixedArray<{}, {n}>", type_name(m, t)),
        Type::Nullable(t, _) if matches!(t.as_ref(), Type::Func(_)) => {
            format!("({}) | null", type_name(m, t))
        }
        Type::Nullable(t, _) => format!("{} | null", type_name(m, t)),
        Type::Generator(t) => format!("Generator<{}>", type_name(m, t)),
        Type::Map(k, v) => format!("Map<{}, {}>", type_name(m, k), type_name(m, v)),
        Type::Set(t) => format!("Set<{}>", type_name(m, t)),
        _ => t.to_string(),
    }
}

// Parameter addresses identify declarations while the completed module stays in place.
fn record_parameters(params: &mut [hir::Param], escaping: &HashMap<usize, hir::EscapeKind>) {
    for param in params {
        param.escape_kind = escaping
            .get(&(param as *const hir::Param as usize))
            .copied()
            .unwrap_or_default();
    }
}
fn record_child(child: hir::HirChildMut<'_>, escaping: &HashMap<usize, hir::EscapeKind>) {
    match child {
        hir::HirChildMut::Expr(expr) => {
            if let E::Lambda { params, .. } = &mut expr.kind {
                record_parameters(params, escaping);
            }
            for child in expr.children_mut() {
                record_child(child, escaping);
            }
        }
        hir::HirChildMut::Stmt(stmt) => {
            for child in stmt.children_mut() {
                record_child(child, escaping);
            }
        }
    }
}

fn value_name(module: &hir::Module, labels: &HashMap<hir::Symbol, String>, expr: &Expr) -> String {
    match &expr.kind {
        E::Local(name, _, _) => format!("value `{name}`"),
        E::Global(symbol, _) => format!(
            "value `{}`",
            labels
                .get(symbol)
                .cloned()
                .unwrap_or_else(|| symbol.source_name())
        ),
        // A §235 conversion of a lambda keeps the name of the lambda.
        E::Cast(inner) if matches!(inner.kind, E::Lambda { .. }) => {
            value_name(module, labels, inner)
        }
        E::Lambda { captures, .. } => format!(
            "lambda capturing {}",
            captures
                .iter()
                .map(|c| format!("`{}`", c.name))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        E::Call {
            callee: Callee::Func(name),
            ..
        } => format!(
            "result of `{}`",
            labels
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.source_name())
        ),
        _ => format!("value of type `{}`", type_name(module, &expr.ty)),
    }
}

fn destination(boundary: &str) -> hir::EscapeKind {
    if matches!(boundary, "C callback" | "aggregate constructor") {
        hir::EscapeKind::CCallback
    } else {
        hir::EscapeKind::Managed
    }
}

/// compiler.md §371 rule 5a: a call of a named lambda carries a copy of the
/// declaration defaults, and its default helper lowers that copy. Each
/// lambda of a copy takes the environment kind of the lambda with its id.
fn sync_default_copies(module: &mut hir::Module) {
    fn kinds(child: hir::HirChild<'_>, out: &mut HashMap<hir::LambdaId, bool>) {
        let children = match child {
            hir::HirChild::Expr(e) => {
                if let E::Lambda {
                    id,
                    owns_environment,
                    ..
                } = &e.kind
                {
                    out.insert(*id, *owns_environment);
                }
                e.children()
            }
            hir::HirChild::Stmt(s) => s.children(),
        };
        for child in children {
            kinds(child, out);
        }
    }
    fn patch(child: hir::HirChildMut<'_>, kinds: &HashMap<hir::LambdaId, bool>) {
        let children = match child {
            hir::HirChildMut::Expr(e) => {
                match &mut e.kind {
                    E::Lambda {
                        id,
                        owns_environment,
                        ..
                    } => {
                        if let Some(owned) = kinds.get(id) {
                            *owns_environment = *owned;
                        }
                    }
                    E::Call {
                        callee:
                            Callee::NamedLambda { defaults, .. }
                            | Callee::LambdaSelf {
                                defaults: Some(defaults),
                                ..
                            },
                        ..
                    } => {
                        for default in defaults
                            .params
                            .iter_mut()
                            .filter_map(|p| p.default.as_mut())
                        {
                            patch(hir::HirChildMut::Expr(default), kinds);
                        }
                    }
                    _ => {}
                }
                e.children_mut()
            }
            hir::HirChildMut::Stmt(s) => s.children_mut(),
        };
        for child in children {
            patch(child, kinds);
        }
    }
    let mut owned = HashMap::new();
    for owner in module.expression_owners() {
        match owner {
            hir::ExpressionOwner::Expr(e) => kinds(hir::HirChild::Expr(e), &mut owned),
            hir::ExpressionOwner::Body { statements, .. } => {
                for s in statements {
                    kinds(hir::HirChild::Stmt(s), &mut owned);
                }
            }
        }
    }
    for owner in module.expression_owners_mut() {
        match owner {
            hir::ExpressionOwnerMut::Expr(e) => patch(hir::HirChildMut::Expr(e), &owned),
            hir::ExpressionOwnerMut::Body(body) => {
                for s in body {
                    patch(hir::HirChildMut::Stmt(s), &owned);
                }
            }
        }
    }
}

// compiler.md §274 rules 1 and 2: only managed escapes select ownership.
fn own_child(child: hir::HirChildMut<'_>, owned: &HashSet<usize>, defaults: &HashSet<usize>) {
    match child {
        hir::HirChildMut::Expr(e) => {
            let selected = owned.contains(&(e as *const Expr as usize));
            // compiler.md §390 rules 1 and 4: a default owns its receiver reference.
            let default = defaults.contains(&(e as *const Expr as usize));
            if let E::Lambda {
                captures,
                owns_environment,
                ..
            } = &mut e.kind
            {
                if selected
                    && !captures.is_empty()
                    && (default || !captures.iter().any(|c| c.name == "this"))
                {
                    *owns_environment = true;
                }
            }
            for child in e.children_mut() {
                own_child(child, owned, defaults);
            }
        }
        hir::HirChildMut::Stmt(s) => {
            for child in s.children_mut() {
                own_child(child, owned, defaults);
            }
        }
    }
}

// compiler.md §331 rule 2: capture analysis reads the final concrete HIR (§135 rule 1).
fn array_index_source(expr: &Expr) -> Option<&Expr> {
    match &expr.kind {
        E::Index { obj, .. } if matches!(obj.ty, Type::Array(_) | Type::FixedArray(_, _)) => {
            Some(obj)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn array_names_preserve_element_precedence() {
        let module = crate::check_program(&[crate::SourceFile::new(
            "names.ts",
            "class Box { v: i32 = 1; }",
        )])
        .unwrap();
        let class = Type::Class(crate::types::ClassId(
            module
                .classes
                .iter()
                .position(|class| class.name == "Box")
                .unwrap(),
        ));
        for (element, expected) in [
            (
                Type::Nullable(Box::new(class.clone()), crate::types::Absence::Null),
                "(Box | null)[]",
            ),
            (
                Type::Func(Box::new(crate::types::FuncType {
                    callback_typedef: None,
                    params: vec![Type::I32],
                    ret: Type::I32,
                })),
                "((i32) => i32)[]",
            ),
            (
                Type::GenericUnion(vec![Type::I32, Type::Bool].into_boxed_slice()),
                "(i32 | boolean)[]",
            ),
        ] {
            assert_eq!(type_name(&module, &Type::array(element)), expected);
        }
    }
}
