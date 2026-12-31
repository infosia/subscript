//! Declaration type decisions and checked initializer ownership (§156).
use super::*;

#[derive(Debug, Clone)]
pub(crate) enum TypeState {
    Undecided,
    InProgress,
    Decided(Type),
    Rejected,
}

/// An unannotated lambda result in progress. A §286 block has a provisional
/// signature; an expression body still needs its type (§290 rules 1 and 2).
pub(super) struct LambdaResultInference {
    pub span: oxc_span::Span,
    pub pos: Pos,
    pub signature: Option<Type>,
    pub depends_on_parent: bool,
    pub rejected: bool,
}

impl TypeState {
    pub(crate) fn decided(ty: Type) -> Self {
        if ty == Type::Error {
            Self::Rejected
        } else {
            Self::Decided(ty)
        }
    }

    pub(crate) fn ty(&self) -> &Type {
        match self {
            Self::Decided(ty) => ty,
            // This is poison for consumers after the decision pass. Reads
            // during a decision go through decide_global or decide_field.
            _ => &Type::Error,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Initializer<'p> {
    pub(super) expression: Rc<ast::Expression<'p>>,
    pub(super) file: usize,
    subst: HashMap<String, Type>,
    class: Option<ClassId>,
    checked: Option<hir::Expr>,
    field_context: Option<field_initializer::FieldInitializer>,
    pending: Vec<DeferredExpression<'p>>,
}

#[derive(Debug, Clone)]
pub(crate) struct DeferredExpression<'p> {
    id: usize,
    work: DeferredWork<'p>,
    frame: FnCtx<'p>,
    file: usize,
    subst: HashMap<String, Type>,
}

#[derive(Debug, Clone)]
pub(crate) enum DeferredWork<'p> {
    Lambda {
        source: Rc<ast::ArrowFunctionExpression<'p>>,
        inferred_void: bool,
        record: Box<lambda_group::LambdaFrame<'p>>,
        params: Vec<ParamSig<'p>>,
        result: Type,
        /// The lambda is the callee of a call (compiler.md §241 rule 2).
        called_at_once: bool,
        /// Its parameter receives a runtime value (§329 rule 2).
        reaction_parameter: bool,
    },
    Arguments {
        source: Rc<Vec<ast::Argument<'p>>>,
        params: Vec<ParamSig<'p>>,
        site: RejectionSite,
        what: String,
        checked: Option<Vec<Option<crate::check::inference::CheckedArgument>>>,
    },
}

#[derive(Clone)]
enum ParameterOwner {
    Function(String),
    Constructor(ClassId),
    Method(ClassId, String, bool),
}

impl<'p> Checker<'p> {
    /// compiler.md §290 rule 1: value reads can use the signature, but a
    /// result read cannot depend on another result still in progress.
    fn provisional_void_signature(&mut self, source: &Initializer) -> Option<Type> {
        let span = expr::unparen_expr(&source.expression).span();
        let index = self
            .lambda_result_inference
            .iter()
            .position(|result| result.span == span)?;
        if self.inferring_result_operand
            && index + 1 < self.lambda_result_inference.len()
            && self.lambda_result_inference[index + 1..]
                .iter()
                .all(|result| result.depends_on_parent)
            && self.lambda_result_inference[index..]
                .iter()
                .any(|result| result.signature.is_some())
        {
            let mut sites = Vec::new();
            for result in &mut self.lambda_result_inference[index..] {
                if !result.rejected {
                    result.rejected = true;
                    sites.push(result.pos.clone());
                }
            }
            for pos in sites {
                self.cycle(pos);
            }
            Some(Type::Error)
        } else {
            let result = &self.lambda_result_inference[index];
            Some(if result.rejected {
                Type::Error
            } else {
                result.signature.clone()?
            })
        }
    }

    pub(crate) fn initializer(
        &self,
        expression: &ast::Expression,
        class: Option<ClassId>,
    ) -> Initializer<'p> {
        Initializer {
            expression: Rc::new(expression.clone_in(self.prog.allocator)),
            file: self.cur_file,
            subst: self.subst.clone(),
            class,
            checked: None,
            field_context: None,
            pending: Vec::new(),
        }
    }

    pub(crate) fn inferred_initializer_type(&mut self, value: &hir::Expr, pos: Pos) -> Type {
        let mut leaf = value;
        while let hir::ExprKind::Assign {
            op: None, value, ..
        } = &leaf.kind
        {
            leaf = value;
        }
        let undefined_assignment = !std::ptr::eq(leaf, value)
            && matches!(leaf.kind, hir::ExprKind::Null)
            && self.apparent_type(&value.ty).absence() == Some(crate::types::Absence::Undefined);
        if self.apparent_type(&value.ty) == Type::Null || undefined_assignment {
            self.reject_subset(
                RejectionSite::NullInitializerInference,
                if undefined_assignment {
                    "cannot infer a type from `undefined`; annotate the declaration"
                } else {
                    "cannot infer a type from `null`; annotate the declaration"
                },
                pos,
            );
            Type::Error
        } else {
            value.ty.clone()
        }
    }

    pub(crate) fn cycle(&mut self, pos: Pos) -> Type {
        if self.function_value_decision {
            return self.parameter_value_cycle(pos);
        }
        self.reject_subset(
            RejectionSite::InitializerTypeCycle,
            "initializer type depends on its own undecided type",
            pos,
        );
        Type::Error
    }

    pub(crate) fn parameter_value_cycle(&mut self, pos: Pos) -> Type {
        self.reject_subset(
            RejectionSite::FunctionValueParameterAnnotationNeeded,
            "avoid a recursive function value in the parameter default",
            pos,
        );
        Type::Error
    }

    pub(crate) fn defers_call_arguments(&self, generic: bool) -> bool {
        self.deciding_type
            && self.initializer_call.is_some()
            && self.initializer_call == self.active_call
            && !generic
    }

    fn decide_initializer(&mut self, source: &mut Initializer<'p>, fx: &mut FnCtx<'p>) -> Type {
        let value_decision = self.function_value_decision;
        let context = self.enter_independent_body();
        let file = std::mem::replace(&mut self.cur_file, source.file);
        let subst = std::mem::replace(&mut self.subst, source.subst.clone());
        let deciding = std::mem::replace(&mut self.deciding_type, true);
        let root = expr::unparen_expr(&source.expression);
        let root_call = matches!(root, ast::Expression::CallExpression(_)).then(|| root.span());
        let initializer_root = self.initializer_root.replace(root.span());
        let call = std::mem::replace(&mut self.initializer_call, root_call);
        let direct_value = value_decision && matches!(root, ast::Expression::Identifier(_));
        let function_value = std::mem::replace(&mut self.function_value_decision, direct_value);
        let diagnostics = self.diags.len();
        let pending = self.deferred_expressions.take();
        let value = fx.with_synthetic_expression(|fx| {
            self.check_expr_with_result_dependency(&source.expression, fx)
        });
        let ty = self.inferred_initializer_type(&value, self.pos(source.expression.span()));
        let ty = if self.diags.len() == diagnostics {
            ty
        } else {
            Type::Error
        };
        source.checked = Some(value);
        source.pending = self.deferred_expressions.replace(pending);
        self.initializer_root = initializer_root;
        self.function_value_decision = function_value;
        self.deciding_type = deciding;
        self.initializer_call = call;
        self.cur_file = file;
        self.subst = subst;
        self.leave_independent_body(context);
        ty
    }

    pub(crate) fn decide_global(&mut self, name: &str, pos: Pos) -> Type {
        self.decide_global_with_entry(name, pos, None)
    }

    pub(super) fn decide_global_with_entry(
        &mut self,
        name: &str,
        pos: Pos,
        entry: Option<FnCtx<'p>>,
    ) -> Type {
        let Some(sig) = self.global_sigs.get(name).cloned() else {
            return Type::Error;
        };
        match sig.state {
            TypeState::Decided(ty) => return ty,
            TypeState::Rejected => return Type::Error,
            TypeState::InProgress => {
                return sig
                    .initializer
                    .as_ref()
                    .and_then(|source| self.provisional_void_signature(source))
                    .unwrap_or_else(|| self.cycle(pos));
            }
            TypeState::Undecided => {}
        }
        // compiler.md §418 rules 2 and 3: only this decision receives the declaration facts.
        if let Some(sig) = self.global_sigs.get_mut(name) {
            sig.state = TypeState::InProgress;
        }
        let mut source = sig.initializer;
        let ty = if let Some(source) = &mut source {
            let mut fx = FnCtx::new(Type::Void, false, None, Evaluation::AtOnce);
            if let Some(entry) = &entry {
                fx.narrowed = entry.narrowed.clone();
                fx.ended_shared_narrowing = entry.ended_shared_narrowing.clone();
            }
            fx.lexical_class = source.class;
            if source.class.is_some() {
                fx.frames[0].missing_this_site = Some(RejectionSite::ThisStaticField);
            }
            self.decide_initializer(source, &mut fx)
        } else {
            Type::Error
        };
        let function_value_required = source.as_ref().and_then(|source| {
            source.checked.as_ref().and_then(|value| {
                self.inferred_function_required(
                    &source.expression,
                    value,
                    &FnCtx::new(Type::Void, false, None, Evaluation::AtOnce),
                )
            })
        });
        if let Some(sig) = self.global_sigs.get_mut(name) {
            sig.function_value_required = function_value_required;
            sig.state = TypeState::decided(ty.clone());
            sig.initializer = source;
        }
        ty
    }

    pub(crate) fn decide_field(&mut self, id: ClassId, name: &str, pos: Pos) -> Type {
        let Some(sig) = self.class_sigs[id.0].fields.get(name) else {
            return self.classes[id.0]
                .fields
                .iter()
                .find(|f| f.name == name)
                .map_or(Type::Error, |f| f.ty.clone());
        };
        match &sig.state {
            TypeState::Decided(ty) => return ty.clone(),
            TypeState::Rejected => return Type::Error,
            TypeState::InProgress => {
                let source = sig.initializer.clone();
                return source
                    .as_ref()
                    .and_then(|source| self.provisional_void_signature(source))
                    .unwrap_or_else(|| self.cycle(pos));
            }
            TypeState::Undecided => {}
        }
        let mut source = sig.initializer.clone();
        if let Some(sig) = self.class_sigs[id.0].fields.get_mut(name) {
            sig.state = TypeState::InProgress;
        }
        let ty = if let Some(source) = &mut source {
            let mut fx = FnCtx::new(
                Type::Void,
                false,
                Some(Type::Class(id)),
                Evaluation::Deferred,
            );
            fx.lexical_class = Some(id);
            if self.classes[id.0].is_descriptor {
                fx.descriptor_default = Some(Type::Class(id));
            } else {
                fx.field_initializer = source.field_context.clone();
            }
            self.decide_initializer(source, &mut fx)
        } else {
            Type::Error
        };
        let diagnostics = self.diags.len();
        self.check_inferred_field_type(id, name, &ty, pos);
        let ty = if self.diags.len() == diagnostics {
            ty
        } else {
            Type::Error
        };
        if let Some(sig) = self.class_sigs[id.0].fields.get_mut(name) {
            sig.state = TypeState::decided(ty.clone());
            sig.initializer = source;
        }
        if let Some(field) = self.classes[id.0]
            .fields
            .iter_mut()
            .find(|f| f.name == name)
        {
            field.ty = ty.clone();
        }
        ty
    }

    /// Decides the parameter types of a lambda in a frame of the lambda.
    /// compiler.md §443.1a: the body receives the frame of the parameter decision.
    pub(crate) fn decide_lambda_parameters(
        &mut self,
        params: &mut [ParamSig<'p>],
        mut record: lambda_group::LambdaFrame<'p>,
        patterns: &ast::FormalParameters,
        pos: Pos,
        reaction_parameter: bool,
        fx: &mut FnCtx<'p>,
    ) -> lambda_group::LambdaFrame<'p> {
        if record.defaults.is_some() {
            return record;
        }
        let context = self.enter_independent_body();
        record.origin_start = fx.async_origins.len();
        let called = !record.frame.deferred;
        let saved = self.enter_lambda(record.frame.clone(), record.parameters, called, fx);
        let defaults =
            self.check_lambda_parameter_defaults(params, patterns, &pos, fx, reaction_parameter);
        record.suspended = Some(Box::new(self.take_lambda_flow(fx)));
        let origins = fx.async_origins.split_off(record.origin_start);
        let groups = fx
            .group_origins
            .iter()
            .copied()
            .filter(|id| *id as usize >= record.origin_start)
            .collect();
        fx.group_origins
            .retain(|id| (*id as usize) < record.origin_start);
        record.origins = Some((origins, groups));
        record.shadowed = fx.shadowed_narrowing_scopes.remove(&(fx.scopes.len() - 1));
        record.parameters = fx.scopes.pop().unwrap_or_default();
        record.frame = fx.frames.pop().unwrap_or(record.frame);
        self.exit_lambda(saved, fx);
        record.defaults = Some(defaults);
        self.leave_independent_body(context);
        #[cfg(test)]
        super::lambda_decision_tests::record(self);
        record
    }

    fn owner_parameter(
        &mut self,
        owner: &ParameterOwner,
        index: usize,
    ) -> Option<&mut ParamSig<'p>> {
        let parameters = match owner {
            ParameterOwner::Function(name) => &mut self.fn_sigs.get_mut(name)?.params,
            ParameterOwner::Constructor(id) => self.class_sigs.get_mut(id.0)?.ctor.as_mut()?,
            ParameterOwner::Method(id, name, is_static) => {
                let signature = self.class_sigs.get_mut(id.0)?;
                let methods = if *is_static {
                    &mut signature.static_methods
                } else {
                    &mut signature.methods
                };
                &mut methods.get_mut(name)?.params
            }
        };
        parameters.get_mut(index)
    }

    fn publish_parameter(&mut self, owner: &ParameterOwner, index: usize, param: &ParamSig<'p>) {
        if let Some(stored) = self.owner_parameter(owner, index) {
            *stored = param.clone();
        }
        if let ParameterOwner::Method(id, name, true) = owner {
            let symbol = static_member_symbol(*id, &self.classes[id.0].name, name);
            if let Some(stored) = self
                .fn_sigs
                .get_mut(&symbol)
                .and_then(|sig| sig.params.get_mut(index))
            {
                *stored = param.clone();
            }
        }
    }

    fn decide_parameters_in(
        &mut self,
        params: &mut [ParamSig<'p>],
        fx: &mut FnCtx<'p>,
        owner: Option<&ParameterOwner>,
    ) {
        let saved_default = std::mem::replace(&mut fx.parameter_default, true);
        let scope_index = fx.scopes.len().saturating_sub(1);
        for (index, param) in params.iter_mut().enumerate() {
            if let Some(stored) = owner.and_then(|owner| self.owner_parameter(owner, index)) {
                *param = stored.clone();
            }
            if matches!(param.state, TypeState::Undecided | TypeState::InProgress) {
                if let Some(scope) = fx.scopes.get_mut(scope_index) {
                    scope.pending.insert(param.name.clone());
                }
                fx.parameter_decisions
                    .insert((scope_index, param.name.clone()));
                if matches!(param.state, TypeState::InProgress) {
                    continue;
                }
                param.state = TypeState::InProgress;
                if let Some(owner) = owner {
                    self.publish_parameter(owner, index, param);
                }
                let ty = param
                    .initializer
                    .as_mut()
                    .map_or(Type::Error, |source| self.decide_initializer(source, fx));
                let ty = if let Some(ParameterOwner::Method(id, _, _)) = owner {
                    let class_parameters = self
                        .instance_arguments
                        .get(id)
                        .map(|(_, args)| args.clone())
                        .unwrap_or_default();
                    if class_parameters.iter().any(|parameter| {
                        self.involves_type_parameter(parameter)
                            && self.default_contains_class_parameter(&ty, parameter)
                    }) {
                        let pos = param
                            .initializer
                            .as_ref()
                            .map(|source| self.pos(source.expression.span()))
                            .unwrap_or_else(|| self.classes[id.0].pos.clone());
                        self.reject_subset(RejectionSite::GenericClassDefaultParameterAnnotationNeeded,
                            "a generic-class default needs a parameter type; annotate the parameter", pos);
                        Type::Error
                    } else {
                        ty
                    }
                } else {
                    ty
                };
                param.state = TypeState::decided(ty);
                fx.parameter_decisions
                    .remove(&(scope_index, param.name.clone()));
                if let Some(owner) = owner {
                    self.publish_parameter(owner, index, param);
                }
            }
            self.declare_in_context(
                &param.name,
                Local {
                    annotated: param.annotated,
                    ty: param.ty().clone(),
                    mutable: true,
                    async_origins: Default::default(),
                    caught: false,
                    function_value_required: None,
                    assignment: Default::default(),
                },
                fx,
            );
        }
        // A delayed default body reads the completed parameter scope.
        let rejected_local_names = fx
            .scopes
            .get(scope_index)
            .map(|scope| scope.rejected_local_names.clone())
            .unwrap_or_default();
        let locals = fx
            .scopes
            .get(scope_index)
            .map(|scope| scope.vars.clone())
            .unwrap_or_default();
        for (index, param) in params.iter_mut().enumerate() {
            if let Some(source) = &mut param.initializer {
                for deferred in &mut source.pending {
                    deferred.frame.parameter_decisions.clear();
                    if let Some(scope) = deferred.frame.scopes.get_mut(scope_index) {
                        for (name, local) in locals.iter() {
                            scope.pending.remove(name);
                            scope.insert_local(
                                name.clone(),
                                local.clone(),
                                rejected_local_names.contains(name),
                            );
                        }
                    }
                }
            }
            if !matches!(param.state, TypeState::InProgress) {
                if let Some(owner) = owner {
                    self.publish_parameter(owner, index, param);
                }
            }
        }
        fx.parameter_default = saved_default;
    }

    // Rule 6 reads declared parameter identity; constraint projection loses that identity.
    fn default_contains_class_parameter(&self, ty: &Type, parameter: &Type) -> bool {
        ty == parameter
            || matches!(ty, Type::Class(id) if self.instance_arguments.get(id)
                .is_some_and(|(_, args)| args.iter().any(|ty| self.default_contains_class_parameter(ty, parameter))))
            || ty
                .contained_types()
                .into_iter()
                .any(|ty| self.default_contains_class_parameter(ty, parameter))
    }

    pub(crate) fn decide_function_parameters(&mut self, name: &str) {
        let method = self.static_method_owners.get(name).cloned();
        if let Some((id, method)) = method {
            self.decide_method_parameters(id, &method, true);
            return;
        }
        let Some(mut sig) = self.fn_sigs.get(name).cloned() else {
            return;
        };
        if !sig
            .params
            .iter()
            .any(|p| matches!(p.state, TypeState::Undecided))
        {
            return;
        }
        let mut fx = FnCtx::new(Type::Void, false, None, Evaluation::Deferred);
        self.enter_local_function_class(name, &mut fx);
        self.decide_parameters_in(
            &mut sig.params,
            &mut fx,
            Some(&ParameterOwner::Function(name.to_string())),
        );
    }

    pub(super) fn decide_member_types(&mut self) {
        // Source order controls decisions; recursive reads decide dependencies.
        for file in 0..self.prog.files.len() {
            if self.prog.files[file].dts {
                continue;
            }
            self.cur_file = file;
            for item in &self.prog.files[file].module.body {
                let Some(decl) = module_decl(item) else {
                    continue;
                };
                if let ast::Declaration::FunctionDeclaration(f) = decl {
                    let symbol = self.declaration_symbol(file, f.declaration_name());
                    self.decide_function_parameters(&symbol);
                }
            }
        }
        let mut index = 0;
        while index < self.classes.len() {
            let id = ClassId(index);
            self.decide_class_member_types(id);
            index += 1;
        }
    }

    pub(super) fn decide_class_member_types(&mut self, id: ClassId) {
        let fields: Vec<_> = self.classes[id.0]
            .fields
            .iter()
            .filter(|field| {
                self.class_sigs[id.0]
                    .fields
                    .get(&field.name)
                    .is_some_and(|sig| matches!(sig.state, TypeState::Undecided))
            })
            .map(|f| (f.name.clone(), f.pos.clone()))
            .collect();
        for (name, pos) in fields {
            self.decide_field(id, &name, pos);
        }
        self.decide_class_parameters(id);
    }

    pub(super) fn callable_field(&mut self, id: ClassId, name: &str) -> bool {
        let Some(field) = self.classes[id.0]
            .fields
            .iter()
            .find(|field| field.name == name)
        else {
            return false;
        };
        let pos = field.pos.clone();
        let ty = self.decide_field(id, name, pos);
        let ty = self.apparent_type(&ty);
        ty == Type::Error || ty.function_type().is_some()
    }

    pub(super) fn field_type_in_progress(&self, class: ClassId, name: &str) -> bool {
        self.class_sigs[class.0]
            .fields
            .get(name)
            .is_some_and(|sig| matches!(sig.state, TypeState::InProgress))
    }

    pub(super) fn field_type(&mut self, id: ClassId, field: &hir::Field) -> Type {
        if self.field_type_in_progress(id, &field.name) {
            self.reject_subset(RejectionSite::FieldTypeReadInProgress,
                format!("the type of field `{}` is read before its initializer has a type; add a type annotation to the field", field.name), field.pos.clone());
            if let Some(sig) = self.class_sigs[id.0].fields.get_mut(&field.name) {
                sig.state = TypeState::Rejected;
            }
            return Type::Error;
        }
        if self.class_sigs[id.0].fields.contains_key(&field.name) {
            self.decide_field(id, &field.name, field.pos.clone())
        } else {
            field.ty.clone()
        }
    }

    // §420 rule 3: mirror signatures decide these fields; this read never decides them.
    pub(super) fn decided_field_type(&self, id: ClassId, field: &hir::Field) -> Type {
        match self.class_sigs[id.0]
            .fields
            .get(&field.name)
            .map(|sig| &sig.state)
        {
            Some(TypeState::Undecided | TypeState::InProgress) => {
                let error = diagnostic(
                    RejectionSite::FieldTypeNotDecided,
                    format!(
                        "internal error: class `{}` field `{}` has no decided type",
                        self.classes[id.0].name, field.name
                    ),
                    field.pos.clone(),
                );
                if !self
                    .diags
                    .0
                    .borrow()
                    .iter()
                    .any(|d| d.message == error.message && d.pos == error.pos)
                {
                    self.diags.push(error);
                }
                Type::Error
            }
            Some(TypeState::Decided(ty)) => ty.clone(),
            Some(TypeState::Rejected) => Type::Error,
            None => field.ty.clone(),
        }
    }

    pub(super) fn decide_declarations(&mut self) {
        // Source order controls decisions; recursive reads decide dependencies.
        for file in 0..self.prog.files.len() {
            if self.prog.files[file].dts {
                continue;
            }
            self.cur_file = file;
            for item in &self.prog.files[file].module.body {
                let Some(decl) = module_decl(item) else {
                    continue;
                };
                if let ast::Declaration::VariableDeclaration(v) = decl {
                    for d in &v.declarations {
                        if let ast::BindingPattern::BindingIdentifier(b) = &d.id {
                            let symbol = self.declaration_symbol(file, &b.name);
                            self.decide_global(&symbol, self.pos(b.span));
                        }
                    }
                }
            }
        }
        for index in 0..self.classes.len() {
            let id = ClassId(index);
            let statics: Vec<_> = self.class_sigs[index]
                .static_fields
                .keys()
                .cloned()
                .collect();
            for name in statics {
                let symbol = static_member_symbol(id, &self.classes[index].name, &name);
                let pos = self
                    .global_sigs
                    .get(&symbol)
                    .and_then(|s| s.initializer.as_ref())
                    .map(|s| self.pos(s.expression.span()))
                    .unwrap_or_else(|| self.classes[index].pos.clone());
                let ty = self.decide_global(&symbol, pos.clone());
                if self.is_context_affine_type(&ty) {
                    self.reject_subset(
                        RejectionSite::ContextAffineStaticField,
                        "Worker, Inbox, and Outbox values may not be static fields",
                        pos,
                    );
                }
                if let Some(sig) = self.global_sigs.get(&symbol).cloned() {
                    self.class_sigs[index].static_fields.insert(name, sig);
                }
            }
        }
    }

    pub(crate) fn decide_class_parameters(&mut self, id: ClassId) {
        self.decide_constructor_parameters(id);
        for is_static in [false, true] {
            let names: Vec<_> = if is_static {
                &self.class_sigs[id.0].static_methods
            } else {
                &self.class_sigs[id.0].methods
            }
            .keys()
            .cloned()
            .collect();
            for name in names {
                self.decide_method_parameters(id, &name, is_static);
            }
        }
    }

    pub(crate) fn decide_constructor_parameters(&mut self, id: ClassId) {
        let Some(mut params) = self.class_sigs[id.0].ctor.clone() else {
            return;
        };
        if !params
            .iter()
            .any(|p| matches!(p.state, TypeState::Undecided))
        {
            return;
        }
        let mut fx = FnCtx::new(
            Type::Void,
            false,
            Some(Type::Class(id)),
            Evaluation::Deferred,
        );
        fx.lexical_class = Some(id);
        self.decide_parameters_in(&mut params, &mut fx, Some(&ParameterOwner::Constructor(id)));
    }

    pub(crate) fn decide_method_parameters(&mut self, id: ClassId, name: &str, is_static: bool) {
        let methods = if is_static {
            &mut self.class_sigs[id.0].static_methods
        } else {
            &mut self.class_sigs[id.0].methods
        };
        let Some(stored) = methods.get_mut(name) else {
            return;
        };
        if !stored
            .params
            .iter()
            .any(|p| matches!(p.state, TypeState::Undecided))
        {
            return;
        }
        let mut sig = stored.clone();
        let mut fx = FnCtx::new(
            Type::Void,
            false,
            (!is_static).then_some(Type::Class(id)),
            Evaluation::Deferred,
        );
        fx.lexical_class = Some(id);
        if is_static {
            fx.frames[0].missing_this_site = Some(RejectionSite::ThisStaticField);
            fx.frames[0].static_this_class = Some(id);
        }
        self.decide_parameters_in(
            &mut sig.params,
            &mut fx,
            Some(&ParameterOwner::Method(id, name.to_string(), is_static)),
        );
        if is_static {
            let symbol = static_member_symbol(id, &self.classes[id.0].name, name);
            self.fn_sigs.insert(symbol, sig);
        }
    }

    pub(super) fn with_expression_work(
        &mut self,
        check: impl FnOnce(&mut Self) -> hir::Expr,
    ) -> hir::Expr {
        self.expression_work.push(None);
        let mut value = check(self);
        if let Some(work) = self.expression_work.pop().flatten() {
            value.pending_work = Some(work);
        }
        value
    }

    pub(crate) fn defer_work(&mut self, work: DeferredWork<'p>, fx: &FnCtx<'p>) {
        let id = self.next_deferred_id;
        self.next_deferred_id += 1;
        if let Some(slot) = self.expression_work.last_mut() {
            *slot = Some(id);
        }
        self.deferred_expressions.push(DeferredExpression {
            id,
            work,
            frame: fx.clone(),
            file: self.cur_file,
            subst: self.subst.clone(),
        });
    }

    pub(crate) fn field_source(
        &self,
        value: &ast::Expression,
        id: ClassId,
        class: &ast::Class,
        current: &ast::PropertyDefinition,
    ) -> Initializer<'p> {
        let mut source = self.initializer(value, Some(id));
        let mut earlier = HashSet::new();
        let mut definite_uninitialized = HashSet::new();
        let mut before = true;
        for member in &class.body.body {
            if let ast::ClassElement::PropertyDefinition(prop) = member {
                if prop.span == current.span {
                    before = false;
                }
                if let ast::PropertyKey::StaticIdentifier(name) = &prop.key {
                    if !prop.r#static && before && prop.value.is_some() {
                        earlier.insert(name.name.to_string());
                    }
                    if !prop.r#static && prop.definite && prop.value.is_none() {
                        definite_uninitialized.insert(name.name.to_string());
                    }
                }
            }
        }
        source.field_context = Some(field_initializer::FieldInitializer {
            class_type: Type::Class(id),
            earlier: earlier.into(),
            definite_uninitialized: definite_uninitialized.into(),
            write: false,
        });
        source
    }

    pub(crate) fn finish_initializer(
        &mut self,
        source: &mut Option<Initializer<'p>>,
    ) -> Option<hir::Expr> {
        let source = source.as_mut()?;
        let mut value = source.checked.take()?;
        if self.deciding_type {
            self.deferred_expressions.append(&mut source.pending);
        } else {
            let pending = self
                .deferred_expressions
                .replace(std::mem::take(&mut source.pending));
            self.finish_expression(&mut value);
            self.deferred_expressions.replace(pending);
        }
        Some(value)
    }

    /// Checks the expression and conversion of a parameter default (§430 rule 2).
    pub(crate) fn check_parameter_default(
        &mut self,
        source: &ast::Expression,
        initializer: &mut Option<Initializer<'p>>,
        ty: &Type,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        // compiler.md §439 rule 2: every parameter default contains its prefix.
        fx.with_synthetic_expression(|fx| {
            let mut value = self
                .finish_parameter_initializer(initializer, ty)
                .unwrap_or_else(|| {
                    self.check_expr(
                        source,
                        (self.apparent_type(ty) != Type::Error).then_some(ty),
                        fx,
                    )
                });
            self.require_expr_assignable(&mut value, ty, fx, "the default value");
            value
        })
    }

    /// Check a handle default in its body so its origins use that body's
    /// registry (compiler.md §329 rule 3). Type inference has its own frame.
    pub(crate) fn finish_parameter_initializer(
        &mut self,
        source: &mut Option<Initializer<'p>>,
        ty: &Type,
    ) -> Option<hir::Expr> {
        if self.apparent_type(ty).holds_async_handle() {
            None
        } else {
            self.finish_initializer(source)
        }
    }

    pub(super) fn finish_expression(
        &mut self,
        value: &mut hir::Expr,
    ) -> Vec<(SyntheticOwnerKind, Vec<hir::Stmt>)> {
        // compiler.md §440 rule 5: copies share the result of each delayed check.
        let pending = value.pending_work;
        if let Some(done) = pending
            .and_then(|id| self.completed_expressions.get(&id))
            .cloned()
        {
            *value = done.0;
            return done.1;
        }
        let mut prefixes = self.finish_expression_children(value);
        if let Some(index) = value
            .pending_work
            .and_then(|id| self.deferred_expressions.iter().position(|d| d.id == id))
        {
            value.pending_work = None;
            let mut deferred = self.deferred_expressions.remove(index);
            let file = std::mem::replace(&mut self.cur_file, deferred.file);
            let subst = std::mem::replace(&mut self.subst, deferred.subst);
            let deciding = std::mem::replace(&mut self.deciding_type, false);
            match deferred.work {
                DeferredWork::Lambda {
                    source,
                    params,
                    result,
                    called_at_once,
                    inferred_void,
                    reaction_parameter,
                    record,
                } => {
                    self.lambda_called_at_once = called_at_once;
                    *value = self.check_lambda_body(
                        &source,
                        (params, *record),
                        (
                            Some(result),
                            crate::check::expr::ContextKind::Contextual,
                            inferred_void,
                            reaction_parameter,
                        ),
                        None,
                        &mut deferred.frame,
                        value.pos.clone(),
                    );
                }
                DeferredWork::Arguments {
                    source,
                    mut params,
                    site,
                    what,
                    mut checked,
                } => {
                    // The child pass completes fixed argument slots before this call slot.
                    if let Some(checked) = &mut checked {
                        let arguments = match &value.kind {
                            hir::ExprKind::Call { args, .. }
                            | hir::ExprKind::New { args, .. }
                            | hir::ExprKind::AsyncCall { args, .. }
                            | hir::ExprKind::AsyncHandleCreate { args, .. } => Some(args),
                            _ => None,
                        };
                        if let Some(arguments) = arguments {
                            for (slot, value) in checked.iter_mut().zip(arguments) {
                                if let Some(slot) = slot {
                                    slot.value = value.clone();
                                }
                            }
                        }
                    }
                    match &value.kind {
                        hir::ExprKind::Call {
                            callee: hir::Callee::Func(symbol),
                            ..
                        }
                        | hir::ExprKind::AsyncHandleCreate {
                            callee: hir::AsyncCallee::Function(symbol),
                            ..
                        }
                        | hir::ExprKind::AsyncCall {
                            callee: hir::AsyncCallee::Function(symbol),
                            ..
                        } => {
                            self.decide_function_parameters(symbol.full_text());
                            if let Some(sig) = self.fn_sigs.get(symbol.full_text()) {
                                params = sig.params.clone();
                            }
                        }
                        hir::ExprKind::Call {
                            callee: hir::Callee::Method { recv, name },
                            ..
                        } => {
                            if let Type::Class(id) = self.apparent_type(&recv.ty) {
                                if let Some(sig) =
                                    self.class_sigs[id.0].methods.get(name.full_text())
                                {
                                    params = sig.params.clone();
                                }
                            }
                        }
                        hir::ExprKind::New { class, .. } => {
                            if let Some(signature) = &self.class_sigs[class.0].ctor {
                                params = signature.clone();
                            }
                        }
                        _ => {}
                    }
                    let owner = deferred
                        .frame
                        .synthetic_owner_kinds
                        .last()
                        .cloned()
                        .unwrap_or(SyntheticOwner::Expression);
                    let complete = |fx: &mut FnCtx<'p>| {
                        let args = self.check_args_with_arguments(
                            site, &params, &source, fx, &value.pos, &what, checked, false,
                        );
                        let mut completed = value.clone();
                        match &mut completed.kind {
                            hir::ExprKind::Call { args: target, .. }
                            | hir::ExprKind::New { args: target, .. }
                            | hir::ExprKind::AsyncCall { args: target, .. }
                            | hir::ExprKind::AsyncHandleCreate { args: target, .. } => {
                                *target = args
                            }
                            _ => {}
                        }
                        completed
                    };
                    let (completed, prefix) = match &owner {
                        SyntheticOwner::Statements(kind) => {
                            deferred.frame.with_synthetic_owner(kind.clone(), complete)
                        }
                        SyntheticOwner::Expression => (
                            deferred.frame.with_synthetic_expression(complete),
                            SyntheticPrefix::default(),
                        ),
                    };
                    *value = completed;
                    if !prefix.is_empty() {
                        if let SyntheticOwner::Statements(owner) = owner {
                            prefixes.push((owner, prefix.into_statements()));
                        }
                    }
                }
            }
            for frame in &deferred.frame.frames {
                if let Some(id) = frame.lambda_id {
                    let captures = self.deferred_captures.entry(id).or_default();
                    for capture in frame.captures.borrow().iter() {
                        if !captures.iter().any(|c| c.name == capture.name) {
                            captures.push(capture.clone());
                        }
                    }
                }
            }
            self.cur_file = file;
            self.subst = subst;
            self.deciding_type = deciding;
        }
        prefixes.extend(self.finish_expression_children(value));
        if let hir::ExprKind::Lambda { id, captures, .. } = &mut value.kind {
            for capture in self.deferred_captures.remove(id).unwrap_or_default() {
                if !captures.iter().any(|c| c.name == capture.name) {
                    captures.push(capture);
                }
            }
        }
        if let Some(id) = pending.filter(|_| value.pending_work.is_none()) {
            self.completed_expressions
                .insert(id, (value.clone(), prefixes.clone()));
        }
        prefixes
    }
}

impl<'p> Checker<'p> {
    /// Read a decided inferred global's initializer for its default call
    /// provenance (compiler.md §320 rules 1–3).
    pub(super) fn global_adapter_source(&self, symbol: &hir::Symbol) -> Option<hir::Expr> {
        let signature = self.global_sigs.get(symbol.full_text())?;
        if signature.mutable || signature.annotated {
            return None;
        }
        signature.initializer.as_ref()?.checked.clone()
    }
    // compiler.md §288 rule 2: a global body can call itself before its initializer is complete.
    pub(super) fn cache_global_lambda_defaults(
        &mut self,
        span: oxc_span::Span,
        id: hir::LambdaId,
        params: &[hir::Param],
    ) {
        let key = self.global_sigs.iter().find_map(|(key, signature)| {
            (signature.named_lambda
                && signature.initializer.as_ref().is_some_and(|source| {
                    super::expr::unparen_expr(&source.expression).span() == span
                }))
            .then(|| key.clone())
        });
        if let Some(signature) = key.and_then(|key| self.global_sigs.get_mut(&key)) {
            signature.lambda_defaults = Some(crate::check::CheckedLambdaDefaults {
                id,
                params: params.to_vec(),
            });
        }
    }

    /// compiler.md §288 rule 1: reuse the checked global initializer's parameters.
    pub(super) fn named_global_lambda_defaults(
        &mut self,
        symbol: &hir::Symbol,
    ) -> Option<crate::check::CheckedLambdaDefaults> {
        let signature = self.global_sigs.get(symbol.full_text())?.clone();
        if !signature.named_lambda {
            return None;
        }
        if let Some(defaults) = signature.lambda_defaults {
            return Some(defaults);
        }
        let mut source = signature.initializer;
        let saved_deciding = std::mem::replace(&mut self.deciding_type, false);
        let value = self.finish_initializer(&mut source);
        self.deciding_type = saved_deciding;
        let value = value?;
        let hir::ExprKind::Lambda { id, params, .. } = &value.kind else {
            return None;
        };
        let defaults = crate::check::CheckedLambdaDefaults {
            id: *id,
            params: params.clone(),
        };
        source.as_mut()?.checked = Some(value);
        let signature = self.global_sigs.get_mut(symbol.full_text())?;
        signature.initializer = source;
        signature.lambda_defaults = Some(defaults.clone());
        Some(defaults)
    }
}

/// Copies field facts for §420 readers without copying initializer bodies.
pub(super) fn field_input(field: &hir::Field) -> hir::Field {
    hir::Field {
        written_non_null: field.written_non_null,
        name: field.name.clone(),
        ty: field.ty.clone(),
        is_defaulted: field.is_defaulted,
        is_absence_capable: field.is_absence_capable,
        init: None,
        foreign_provenance: None,
        pos: field.pos.clone(),
    }
}

/// Copies only the facts that field readers use (§420 rule 6).
pub(super) fn field_inputs(fields: &[hir::Field]) -> Vec<hir::Field> {
    fields.iter().map(field_input).collect()
}
