use super::*;
use crate::check::rejection::RejectionSite;

/// A generic-class instance that an alias named before every alias
/// resolved. Its members resolve after the aliases (§202.1 rule 3).
#[derive(Clone)]
pub(crate) struct PendingInstanceShape {
    id: ClassId,
    key: String,
    types: Vec<Type>,
    positions: Vec<Pos>,
    pos: Pos,
    root: bool,
    chain: Vec<instance_chain::InstanceRequest>,
}

impl<'p> Checker<'p> {
    fn queue_instance_body(&self) -> bool {
        self.deciding_type || self.body_phase == top_level_flow::BodyPhase::Queued
    }

    // ----- generic monomorphization (in HIR: templates never survive) -----

    /// Assigns an instance symbol from its template identity and nominal argument types.
    pub(crate) fn mono_name(&mut self, base: &str, args: &[Type]) -> String {
        let args: Vec<_> = args.iter().map(Type::instance_type).collect();
        let key = format!("{base:?}:{args:?}");
        if let Some(symbol) = self.instance_symbols.get(&key) {
            return symbol.clone();
        }
        let rendered: Vec<String> = args.iter().map(|ty| self.type_name(ty)).collect();
        let name = format!("{}<{}>", source_name(base), rendered.join(", "));
        let symbol = identity::instance_symbol(&key, &name);
        self.instance_symbols.insert(key, symbol.clone());
        symbol
    }

    /// Checks roots and concrete instances; nested opaque instances resolve signatures only (§140 rule 4a).
    fn instance_body_is_checked(&self, args: &[Type], root: bool) -> bool {
        root || !args
            .iter()
            .any(|argument| self.involves_type_parameter(argument))
    }

    /// Applies the type-parameter constraints of a template at `args`
    /// (compiler.md §135.1 rule 2b). The caller has bound each parameter.
    ///
    /// The root instance of an opaque check records that its opaque type
    /// parameter type has a constraint (§135.1 rule 2). Every other instance checks each
    /// argument against its constraint and reports an argument that does
    /// not satisfy it at that type argument (`positions`, or `pos` when
    /// the argument has no position). Returns false when an argument does
    /// not satisfy its constraint.
    fn apply_type_parameter_constraints(
        &mut self,
        declaration: Option<&ast::TSTypeParameterDeclaration>,
        args: &[Type],
        root: bool,
        positions: &[Pos],
        pos: &Pos,
    ) -> bool {
        let Some(declaration) = declaration else {
            return true;
        };
        let mut satisfied = true;
        for (index, (parameter, argument)) in declaration.params.iter().zip(args).enumerate() {
            let Some(constraint) = &parameter.constraint else {
                continue;
            };
            let constraint = self.resolve_constraint(constraint);
            if self.apparent_type(&constraint) == Type::Error {
                satisfied = false;
            }
            if root && self.is_type_parameter(argument) {
                self.constrain_opaque_param(argument, constraint);
                continue;
            }
            if self.satisfies_constraint(argument, &constraint) {
                if matches!(constraint, Type::Interface(_))
                    && !self.involves_type_parameter(argument)
                {
                    self.subst.insert(
                        parameter.name.name.to_string(),
                        Type::ConstrainedInstance(Box::new(crate::types::ConstrainedInstance {
                            identity: parameter.name.span.start,
                            name: parameter.name.name.to_string(),
                            constraint: Some(constraint),
                            instance: argument.instance_type(),
                        })),
                    );
                }
                continue;
            }
            satisfied = false;
            let position = positions.get(index).cloned().unwrap_or_else(|| pos.clone());
            if let Type::Interface(interface) = &constraint {
                // §208.1 rule 4: `tsc` also rejects a type parameter
                // argument that has no satisfying constraint.
                let site = if self.is_type_parameter(argument) {
                    RejectionSite::InterfaceConstraintParameter
                } else {
                    RejectionSite::InterfaceConstraintUndeclared
                };
                self.reject_undeclared_interface(site, argument, interface, position);
                continue;
            }
            let argument_name = self.type_name(argument);
            let constraint_name = self.type_name(&constraint);
            self.reject_subset(if matches!((&self.apparent_type(argument), &self.apparent_type(&constraint)), (Type::Class(_), Type::Class(_))) { RejectionSite::GenericConstraintIdentity } else { RejectionSite::GenericConstraintMismatch }, format!(
                    "type argument `{argument_name}` does not satisfy the constraint `{constraint_name}` of `{}`",
                    parameter.name.name
                ), position);
        }
        if root {
            for (parameter, argument) in declaration.params.iter().zip(args) {
                if self.constraint_cycle(argument) {
                    satisfied = false;
                    self.reject_subset(
                        RejectionSite::GenericConstraintCycle,
                        format!(
                            "type parameter `{}` has a circular constraint",
                            parameter.name.name
                        ),
                        self.pos(parameter.span),
                    );
                }
            }
        }
        satisfied
    }

    /// True when the type argument `argument` satisfies the constraint
    /// `constraint` (compiler.md §135.1 rule 2b): the checker's
    /// assignability after [`Self::numeric_normal_form`] of both types.
    /// Parameter arguments first follow direct constraints and preserve identity (§143 rule 1b).
    fn satisfies_constraint(&self, argument: &Type, constraint: &Type) -> bool {
        self.satisfies_constraint_through_parameters(argument, constraint, &mut Vec::new())
    }

    fn satisfies_constraint_through_parameters(
        &self,
        argument: &Type,
        constraint: &Type,
        seen: &mut Vec<usize>,
    ) -> bool {
        if let Type::ConstrainedInstance(instance) = argument {
            return self.satisfies_constraint_through_parameters(
                &instance.instance,
                constraint,
                seen,
            );
        }
        // §143 rule 1b preserves identity before each constraint step.
        if self.involves_type_parameter(argument) && self.assignable(argument, constraint) {
            return true;
        }
        if let Type::TypeParameter(parameter) = argument {
            if seen.contains(&parameter.identity) {
                return false;
            }
            seen.push(parameter.identity);
            let result = self.direct_constraint(parameter).is_some_and(|bound| {
                self.satisfies_constraint_through_parameters(bound, constraint, seen)
            });
            seen.pop();
            return result;
        }
        if let Type::Interface(interface) = constraint {
            return self.declares_interface(argument, interface.identity);
        }
        self.assignable(
            &self.numeric_normal_form(argument),
            &self.numeric_normal_form(constraint),
        )
    }

    /// `ty` with every numeric type (the sized integers, `f16`, `f32`,
    /// `f64`, `number`) replaced with the one type `number`, at any depth
    /// (compiler.md §135.1 rule 2b).
    ///
    /// A generic class instance becomes the first instance of its template
    /// whose type arguments have the same normal form, so two instances
    /// compare by their type arguments and the check makes no instance.
    fn numeric_normal_form(&self, ty: &Type) -> Type {
        let normal = |inner: &Type| Box::new(self.numeric_normal_form(inner));
        match ty {
            numeric if numeric.is_numeric() => Type::F64,
            Type::Class(id) => Type::Class(self.normal_instance(*id)),
            Type::FixedArray(element, len) => Type::FixedArray(normal(element), *len),
            Type::Array(element) => Type::Array(normal(element)),
            Type::Map(key, value) => Type::Map(normal(key), normal(value)),
            Type::Set(element) => Type::Set(normal(element)),
            Type::Worker(input, output) => Type::Worker(normal(input), normal(output)),
            Type::Inbox(message) => Type::Inbox(normal(message)),
            Type::Outbox(message) => Type::Outbox(normal(message)),
            Type::Func(signature) => Type::Func(Box::new(crate::types::FuncType {
                callback_typedef: signature.callback_typedef.clone(),
                params: signature
                    .params
                    .iter()
                    .map(|param| self.numeric_normal_form(param))
                    .collect(),
                ret: self.numeric_normal_form(&signature.ret),
            })),
            Type::Nullable(inner, absence) => Type::Nullable(normal(inner), *absence),
            Type::Generator(item) => Type::Generator(normal(item)),
            Type::AsyncHandle(result) => Type::AsyncHandle(normal(result)),
            Type::IterResult(item) => Type::IterResult(normal(item)),
            other => other.clone(),
        }
    }

    /// The first instance of the template of `id` whose type arguments
    /// have the normal form of the type arguments of `id` (compiler.md
    /// §135.1 rule 2b). A class that is not a generic instance is itself.
    fn normal_instance(&self, id: ClassId) -> ClassId {
        let Some((key, args)) = self.instance_arguments.get(&id) else {
            return id;
        };
        self.instance_arguments
            .iter()
            .filter(|(_, (other_key, other_args))| {
                other_key == key
                    && other_args.len() == args.len()
                    && other_args
                        .iter()
                        .zip(args)
                        .all(|(other, argument)| self.same_normal_form(other, argument))
            })
            .map(|(other, _)| *other)
            .min_by_key(|other| other.0)
            .unwrap_or(id)
    }

    /// True when `a` and `b` have the same [`Self::numeric_normal_form`].
    ///
    /// The comparison walks both types together, so it ends at the depth
    /// of the two types: it does not search the instances of a nested
    /// template.
    fn same_normal_form(&self, a: &Type, b: &Type) -> bool {
        if a.is_numeric() && b.is_numeric() {
            return true;
        }
        match (a, b) {
            (Type::Class(x), Type::Class(y)) => {
                x == y
                    || match (
                        self.instance_arguments.get(x),
                        self.instance_arguments.get(y),
                    ) {
                        (Some((x_key, x_args)), Some((y_key, y_args))) => {
                            x_key == y_key
                                && x_args.len() == y_args.len()
                                && x_args
                                    .iter()
                                    .zip(y_args)
                                    .all(|(x, y)| self.same_normal_form(x, y))
                        }
                        _ => false,
                    }
            }
            (Type::FixedArray(_, x_len), Type::FixedArray(_, y_len)) if x_len != y_len => false,
            _ => {
                let (a_inner, b_inner) = (a.contained_types(), b.contained_types());
                if std::mem::discriminant(a) != std::mem::discriminant(b)
                    || a_inner.len() != b_inner.len()
                {
                    return false;
                }
                if a_inner.is_empty() {
                    return a == b;
                }
                a_inner
                    .into_iter()
                    .zip(b_inner)
                    .all(|(x, y)| self.same_normal_form(x, y))
            }
        }
    }

    /// Checks the constraints of a template at `args` for a type argument
    /// list whose instance already exists (compiler.md §135.1 rule 2b:
    /// each site is checked).
    fn check_constraints_at_site(
        &mut self,
        file: usize,
        type_params: &[String],
        declaration: Option<&ast::TSTypeParameterDeclaration>,
        args: &[Type],
        positions: &[Pos],
        pos: &Pos,
    ) {
        if !declaration.is_some_and(|declaration| {
            declaration
                .params
                .iter()
                .any(|parameter| parameter.constraint.is_some())
        }) {
            return;
        }
        let saved_file = self.cur_file;
        let saved_subst = std::mem::take(&mut self.subst);
        let saved_context = self.enter_independent_body();
        self.cur_file = file;
        for (param, arg) in type_params.iter().zip(args) {
            self.subst.insert(param.clone(), arg.instance_type());
        }
        let diagnostics = self.diags.len();
        self.apply_type_parameter_constraints(declaration, args, false, positions, pos);
        self.instance_diagnostic_ranges
            .push(diagnostics..self.diags.len());
        self.cur_file = saved_file;
        self.subst = saved_subst;
        self.leave_independent_body(saved_context);
    }

    /// Instantiates a generic function at explicit type arguments and
    /// checks its body immediately. Returns the instance name.
    ///
    /// `positions` holds the source position of each type argument.
    pub(crate) fn instantiate_fn(
        &mut self,
        key: &str,
        arguments: &InstanceArguments,
        pos: Pos,
    ) -> Option<String> {
        let args = &arguments.types;
        let positions = &arguments.positions;
        let template = self.generic_fns.get(key)?.clone();
        if template.rejected {
            return None;
        }
        if template.type_params.len() != args.len() {
            self.reject_subset(
                RejectionSite::GenericFunctionTypeArgumentCount,
                format!(
                    "`{}` expects {} type argument(s), got {}",
                    source_name(key),
                    template.type_params.len(),
                    args.len()
                ),
                pos,
            );
            return None;
        }
        if !self.enter_instance(key, &template.type_params, arguments, &pos) {
            return None;
        }
        let name = self.mono_name(key, args);
        if self.fn_sigs.contains_key(&name) {
            self.check_constraints_at_site(
                template.file,
                &template.type_params,
                template.function.type_parameters.as_deref(),
                args,
                positions,
                &pos,
            );
            self.instance_chain.pop();
            return Some(name);
        }
        let saved_file = self.cur_file;
        let saved_subst = std::mem::take(&mut self.subst);
        let saved_context = self.enter_independent_body();
        self.cur_file = template.file;
        for (param, arg) in template.type_params.iter().zip(args) {
            self.subst.insert(param.clone(), arg.instance_type());
        }
        let root = std::mem::take(&mut self.opaque_root);
        let diagnostics = self.diags.len();
        let satisfied = self.apply_type_parameter_constraints(
            template.function.type_parameters.as_deref(),
            args,
            root,
            positions,
            &pos,
        );
        let check_body = satisfied && self.instance_body_is_checked(args, root);
        let mut sig = self.resolve_fn_sig(&template.function, pos.clone());
        if self.apparent_type(&sig.ret) != Type::Error {
            sig.result_template = self.instance_result_template(&template.function, &pos);
        }
        self.fn_sigs.insert(name.clone(), sig);
        // §207.1 rule 2a: an instance keeps the class body of its template.
        if let Some(class) = self.local_function_classes.get(key).cloned() {
            self.local_function_classes.insert(name.clone(), class);
        }
        self.decide_function_parameters(&name);
        let sig = self.fn_sigs[&name].clone();
        if check_body && self.queue_instance_body() {
            self.defer_function_body(&template.function, &name, None, false, &pos);
        }
        let function = (check_body && !self.queue_instance_body())
            .then(|| {
                self.check_function(
                    &template.function,
                    &name,
                    false,
                    &sig,
                    (None, None),
                    false,
                    pos,
                )
            })
            .flatten();
        if let Some(function) = function {
            self.functions.push(function);
        }
        self.instance_diagnostic_ranges
            .push(diagnostics..self.diags.len());
        self.cur_file = saved_file;
        self.subst = saved_subst;
        self.leave_independent_body(saved_context);
        self.instance_chain.pop();
        Some(name)
    }

    /// Instantiates a generic method at explicit type arguments and
    /// checks its body immediately (§82.4 rule 3). Returns the instance
    /// name, which is the monomorphized name `m<A>`.
    ///
    /// The instance is an ordinary method of the class in the namespace
    /// that `is_static` selects. Every consumer of a method name sees the
    /// instance name; no template reaches the HIR. `positions` holds the
    /// source position of each type argument.
    pub(crate) fn instantiate_method(
        &mut self,
        id: ClassId,
        name: &str,
        arguments: &InstanceArguments,
        is_static: bool,
        pos: Pos,
    ) -> Option<String> {
        let args = &arguments.types;
        let positions = &arguments.positions;
        let template = if is_static {
            self.class_sigs[id.0]
                .static_generic_methods
                .get(name)?
                .clone()
        } else {
            self.class_sigs[id.0].generic_methods.get(name)?.clone()
        };
        if template.rejected {
            return None;
        }
        if template.type_params.len() != args.len() {
            self.reject_subset(
                RejectionSite::GenericMethodTypeArgumentCount,
                format!(
                    "`{}` expects {} type argument(s), got {}",
                    name,
                    template.type_params.len(),
                    args.len()
                ),
                pos,
            );
            return None;
        }
        let base = format!("[[identity:method:{}]]{name}", id.0);
        let chain_key = format!("[[identity:method:{}:{is_static}]]{name}", id.0);
        if !self.enter_instance(&chain_key, &template.type_params, arguments, &pos) {
            return None;
        }
        let instance = self.mono_name(&base, args);
        let known = if is_static {
            self.class_sigs[id.0].static_methods.contains_key(&instance)
        } else {
            self.class_sigs[id.0].methods.contains_key(&instance)
        };
        if known {
            self.check_constraints_at_site(
                template.file,
                &template.type_params,
                template.function.type_parameters.as_deref(),
                args,
                positions,
                &pos,
            );
            self.instance_chain.pop();
            return Some(instance);
        }
        let saved_file = self.cur_file;
        let saved_subst = std::mem::take(&mut self.subst);
        let saved_context = self.enter_independent_body();
        self.cur_file = template.file;
        for (param, arg) in template.type_params.iter().zip(args) {
            self.subst.insert(param.clone(), arg.instance_type());
        }
        let root = std::mem::take(&mut self.opaque_root);
        let diagnostics = self.diags.len();
        let satisfied = self.apply_type_parameter_constraints(
            template.function.type_parameters.as_deref(),
            args,
            root,
            positions,
            &pos,
        );
        let check_body = satisfied && self.instance_body_is_checked(args, root);
        let mut sig = self.resolve_fn_sig(&template.function, pos.clone());
        if self.apparent_type(&sig.ret) != Type::Error {
            sig.result_template = self.instance_result_template(&template.function, &pos);
        }
        // The signature lands before the body check, so a recursive call
        // inside the body resolves against this instance.
        let function_name = if is_static {
            let symbol = static_member_symbol(id, &self.classes[id.0].name, &instance);
            self.class_sigs[id.0]
                .static_methods
                .insert(instance.clone(), sig.clone());
            self.static_method_owners
                .insert(symbol.clone(), (id, instance.clone()));
            self.fn_sigs.insert(symbol.clone(), sig.clone());
            symbol
        } else {
            self.class_sigs[id.0]
                .methods
                .insert(instance.clone(), sig.clone());
            instance.clone()
        };
        self.decide_method_parameters(id, &instance, is_static);
        sig = if is_static {
            self.class_sigs[id.0].static_methods[&instance].clone()
        } else {
            self.class_sigs[id.0].methods[&instance].clone()
        };
        if check_body && self.queue_instance_body() {
            self.defer_function_body(
                &template.function,
                &function_name,
                Some(id),
                is_static,
                &pos,
            );
        }
        let function = (check_body && !self.queue_instance_body())
            .then(|| {
                self.check_function(
                    &template.function,
                    &function_name,
                    false,
                    &sig,
                    (
                        Some(Type::Class(id)),
                        is_static.then_some(RejectionSite::ThisStaticField),
                    ),
                    false,
                    pos,
                )
            })
            .flatten();
        if let Some(function) = function {
            if is_static {
                self.functions.push(function);
            } else {
                self.classes[id.0].methods.push(function);
            }
        }
        self.instance_diagnostic_ranges
            .push(diagnostics..self.diags.len());
        self.cur_file = saved_file;
        self.subst = saved_subst;
        self.leave_independent_body(saved_context);
        self.instance_chain.pop();
        Some(instance)
    }

    /// Instantiates a generic class at explicit type arguments, checking
    /// its shape and bodies immediately. Returns the instance id.
    /// `positions` holds the source position of each type argument.
    ///
    /// An argument that is the error type gives no instance: the instance
    /// type is the error type (compiler.md §132 rule 2a). The type-argument
    /// count does not depend on the argument types, so a wrong count
    /// reports first.
    pub(crate) fn instantiate_class(
        &mut self,
        key: &str,
        arguments: &InstanceArguments,
        pos: Pos,
    ) -> Option<ClassId> {
        let args = &arguments.types;
        let positions = &arguments.positions;
        let template = self.generic_classes.get(key)?.clone();
        if template.type_params.len() != args.len() {
            self.reject_subset(
                RejectionSite::GenericClassTypeArgumentCount,
                format!(
                    "`{}` expects {} type argument(s), got {}",
                    source_name(key),
                    template.type_params.len(),
                    args.len()
                ),
                pos,
            );
            return None;
        }
        if args.contains(&Type::Error) {
            return None;
        }
        if template.has_static_member || !template.rejected_generic_methods.is_empty() {
            return None;
        }
        if !self.enter_instance(key, &template.type_params, arguments, &pos) {
            return None;
        }
        let name = self.mono_name(key, args);
        if let Some(&id) = self.class_ids.get(&name) {
            self.check_constraints_at_site(
                template.file,
                &template.type_params,
                template.class.type_parameters.as_deref(),
                args,
                positions,
                &pos,
            );
            self.instance_chain.pop();
            return Some(id);
        }
        if self.defer_instance_shapes {
            // §202.1 rule 3: the members resolve after every alias.
            let id = self.register_instance(key, &name, &template, args);
            self.pending_instance_shapes.push(PendingInstanceShape {
                id,
                key: key.to_string(),
                types: args.to_vec(),
                positions: positions.to_vec(),
                pos,
                root: std::mem::take(&mut self.opaque_root),
                chain: self.instance_chain.clone(),
            });
            self.instance_chain.pop();
            return Some(id);
        }
        let saved_file = self.cur_file;
        let saved_subst = std::mem::take(&mut self.subst);
        let saved_context = self.enter_independent_body();
        self.cur_file = template.file;
        for (param, arg) in template.type_params.iter().zip(args) {
            self.subst.insert(param.clone(), arg.instance_type());
        }
        let root = std::mem::take(&mut self.opaque_root);
        let diagnostics = self.diags.len();
        let satisfied = self.apply_type_parameter_constraints(
            template.class.type_parameters.as_deref(),
            args,
            root,
            positions,
            &pos,
        );
        let check_body = satisfied && self.instance_body_is_checked(args, root);
        let id = self.register_instance(key, &name, &template, args);
        self.complete_instance(id, &template, check_body);
        self.instance_diagnostic_ranges
            .push(diagnostics..self.diags.len());
        self.cur_file = saved_file;
        self.subst = saved_subst;
        self.leave_independent_body(saved_context);
        self.instance_chain.pop();
        Some(id)
    }

    /// Declares the instance class `name` of template `key` at `args`.
    fn register_instance(
        &mut self,
        key: &str,
        name: &str,
        template: &GenericClass<'p>,
        args: &[Type],
    ) -> ClassId {
        let id = self.new_class(
            name,
            template.is_value,
            template.is_descriptor,
            template.alignment_override.clone(),
            template.pos.clone(),
        );
        self.instance_arguments.insert(
            id,
            (
                key.to_string(),
                args.iter().map(Type::instance_type).collect(),
            ),
        );
        if args
            .iter()
            .any(|argument| self.involves_type_parameter(argument))
        {
            self.opaque_instances.insert(id);
        }
        id
    }

    /// Resolves the members of instance `id` and checks or queues its body.
    fn complete_instance(&mut self, id: ClassId, template: &GenericClass<'p>, check_body: bool) {
        let context = self.enter_independent_body();
        self.resolve_class_shape(id, &template.class, template.declared);
        if check_body && (!self.signatures_resolved || self.queue_instance_body()) {
            self.pending_instance_bodies
                .push((id, self.instance_chain.clone()));
        } else if check_body && template.is_descriptor {
            self.check_descriptor_defaults(id, &template.class);
        } else if check_body {
            self.check_class_body(id, &template.class, template.declared);
        }
        self.leave_independent_body(context);
    }

    /// Completes each instance that an alias named while the aliases
    /// resolved (§202.1 rule 3). Every alias is resolved here.
    pub(crate) fn complete_pending_instance_shapes(&mut self) {
        for pending in self.pending_instance_shapes.take() {
            let Some(template) = self.generic_classes.get(&pending.key).cloned() else {
                self.reject_subset(
                    RejectionSite::DeferredInstanceTemplateMissing,
                    "internal error: deferred instance has no generic template",
                    Pos::new("", 1, 1),
                );
                continue;
            };
            let saved_file = self.cur_file;
            let saved_subst = std::mem::take(&mut self.subst);
            let saved_context = self.enter_independent_body();
            let saved_chain = std::mem::replace(&mut self.instance_chain, pending.chain);
            self.cur_file = template.file;
            self.subst = template
                .type_params
                .iter()
                .cloned()
                .zip(pending.types.iter().map(Type::instance_type))
                .collect();
            let diagnostics = self.diags.len();
            let satisfied = self.apply_type_parameter_constraints(
                template.class.type_parameters.as_deref(),
                &pending.types,
                pending.root,
                &pending.positions,
                &pending.pos,
            );
            let check_body =
                satisfied && self.instance_body_is_checked(&pending.types, pending.root);
            self.complete_instance(pending.id, &template, check_body);
            self.instance_diagnostic_ranges
                .push(diagnostics..self.diags.len());
            self.instance_chain = saved_chain;
            self.cur_file = saved_file;
            self.subst = saved_subst;
            self.leave_independent_body(saved_context);
        }
    }

    /// Checks deferred instance bodies with all module signatures (§138 rule 1).
    pub(crate) fn check_pending_instance_bodies(&mut self) {
        for (id, chain) in self.pending_instance_bodies.take() {
            let Some((key, args)) = self.instance_arguments.get(&id).cloned() else {
                self.reject_subset(
                    RejectionSite::DeferredInstanceArgumentsMissing,
                    "internal error: deferred instance has no type arguments",
                    Pos::new("", 1, 1),
                );
                continue;
            };
            let Some(template) = self.generic_classes.get(&key).cloned() else {
                self.reject_subset(
                    RejectionSite::DeferredInstanceTemplateMissing,
                    "internal error: deferred instance has no generic template",
                    Pos::new("", 1, 1),
                );
                continue;
            };
            let saved_file = self.cur_file;
            let saved_subst = std::mem::take(&mut self.subst);
            let saved_context = self.enter_independent_body();
            self.cur_file = template.file;
            self.subst = template
                .type_params
                .iter()
                .cloned()
                .zip(args.iter().map(Type::instance_type))
                .collect();
            let saved_chain = std::mem::replace(&mut self.instance_chain, chain);
            let diagnostics = self.diags.len();
            // compiler.md §335 rule 1b: deferred bodies restore only their own constraints.
            self.apply_type_parameter_constraints(
                template.class.type_parameters.as_deref(),
                &args,
                false,
                &[],
                &template.pos,
            );
            if template.is_descriptor {
                self.check_descriptor_defaults(id, &template.class);
            } else {
                self.check_class_body(id, &template.class, template.declared);
            }
            self.instance_diagnostic_ranges
                .push(diagnostics..self.diags.len());
            self.instance_chain = saved_chain;
            self.cur_file = saved_file;
            self.subst = saved_subst;
            self.leave_independent_body(saved_context);
        }
    }

    /// The constructor parameter counts `(total, required)` of the generic
    /// class template `key`, read from its declaration.
    ///
    /// The counts do not depend on the type arguments, so a construction
    /// with an error type argument, which gives no instance (§132 rule
    /// 2a), still reports a wrong argument count. `None` when the template
    /// gives no constructed instance for another reason: an unknown key, a
    /// descriptor or ambient template, or a template that
    /// [`Checker::instantiate_class`] rejects.
    pub(crate) fn template_constructor_arity(&self, key: &str) -> Option<(usize, usize)> {
        let template = self.generic_classes.get(key)?;
        if template.is_descriptor
            || template.declared
            || template.has_static_member
            || !template.rejected_generic_methods.is_empty()
        {
            return None;
        }
        let mut total = 0;
        let mut required = 0;
        for member in &template.class.body.body {
            let ast::ClassElement::MethodDefinition(ctor) = member else {
                continue;
            };
            if ctor.kind != ast::MethodDefinitionKind::Constructor {
                continue;
            }
            // The shape keeps the last constructor.
            total = 0;
            required = 0;
            for parameter in &ctor.value.params.items {
                total += 1;
                if parameter.initializer.is_none() {
                    required = total;
                }
            }
            if ctor.value.params.rest.is_some() {
                total += 1;
                required = total;
            }
        }
        Some((total, required))
    }
}
