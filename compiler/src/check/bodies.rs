use super::*;
use crate::check::rejection::RejectionSite;
use crate::check::top_level_facts::TopLevelFacts;

impl<'p> Checker<'p> {
    // ----- pass C: bodies -----

    pub(super) fn check_bodies(&mut self, file: usize) {
        let module = &self.prog.files[file].module;
        // compiler.md §379 rule 1, §380 rule 1: the statements at the top
        // level are one flow. Each statement has its own context, so the
        // facts of the places with a global root pass from one to the next.
        let mut facts = TopLevelFacts::default();
        for item in &module.body {
            match item {
                ast::Statement::ExportDeclaration(export) => {
                    self.check_body_decl(&export.declaration, true, &mut facts)
                }
                item if item.as_declaration().is_some() => {
                    if let Some(declaration) = item.as_declaration() {
                        self.check_body_decl(declaration, false, &mut facts);
                    }
                }
                item if !item.is_module_declaration() => {
                    let s = item;
                    let mut fx = FnCtx::new(
                        Type::Void,
                        false,
                        None,
                        Evaluation::AtOnce,
                        self.diags.clone(),
                    );
                    facts.enter(&mut fx);
                    let mut out = Vec::new();
                    self.check_stmt(s, &mut fx, &mut out);
                    facts.leave(&fx);
                    let out = if has_dispose_binding(&out) {
                        using_scope::structure(out, &mut self.next_using_switch_id)
                    } else {
                        out
                    };
                    self.top_level.extend(out);
                }
                _ => {}
            }
        }
    }

    pub(super) fn check_descriptor_defaults_in_file(&mut self, file: usize) {
        let module = &self.prog.files[file].module;
        for item in &module.body {
            let Some(decl) = module_decl(item) else {
                continue;
            };
            let ast::Declaration::ClassDeclaration(class) = decl else {
                continue;
            };
            if class.type_parameters.is_some() {
                continue;
            }
            let Some(&id) = self
                .class_ids
                .get(&self.declaration_symbol(file, class.declaration_name().as_ref()))
            else {
                continue;
            };
            if self.classes[id.0].is_descriptor {
                self.check_descriptor_defaults(id, class);
            }
        }
    }

    pub(super) fn check_descriptor_defaults(&mut self, id: ClassId, class: &ast::Class) {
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
        for member in &class.body.body {
            let ast::ClassElement::PropertyDefinition(prop) = member else {
                continue;
            };
            let ast::PropertyKey::StaticIdentifier(key) = &prop.key else {
                continue;
            };
            let Some(value) = &prop.value else {
                continue;
            };
            let field_ty = self.classes[id.0]
                .fields
                .iter()
                .find(|field| field.name == key.name.as_ref() && field.is_defaulted)
                .map(|field| field.ty.clone());
            let Some(field_ty) = field_ty else {
                continue;
            };
            let mut fx = FnCtx::new(
                Type::Void,
                false,
                None,
                Evaluation::Deferred,
                self.diags.clone(),
            );
            fx.lexical_class = Some(id);
            fx.descriptor_default = Some(Type::Class(id));
            let mut initializer = self.class_sigs[id.0]
                .fields
                .get(key.name.as_ref())
                .and_then(|sig| sig.initializer.clone());
            let cached = self.finish_initializer(&mut initializer);
            let checked = if let Some(value) = cached {
                value
            } else {
                fx.with_synthetic_owner(
                    SyntheticOwnerKind::Initializer(self.pos(value.span())),
                    |fx| {
                        let mut checked = self.check_expr(value, Some(&field_ty), fx);
                        self.require_expr_assignable(
                            &mut checked,
                            &field_ty,
                            fx,
                            "the descriptor member default",
                        );
                        checked
                    },
                )
                .0
            };
            if let Some(field) = self.classes[id.0]
                .fields
                .iter_mut()
                .find(|field| field.name == key.name.as_ref())
            {
                field.init = Some(checked);
            }
        }
    }

    /// Checks a declaration at the top level of a module. `facts` holds
    /// the facts of the top-level flow (compiler.md §379 rules 1 and 2,
    /// §380 rules 1 to 4). The declaration of a module global reads and
    /// changes them, and a class declaration applies the code of its
    /// static initializers to them. A function declaration runs no code.
    fn check_body_decl(
        &mut self,
        decl: &ast::Declaration,
        exported: bool,
        facts: &mut TopLevelFacts,
    ) {
        match decl {
            ast::Declaration::FunctionDeclaration(f) if f.type_parameters.is_none() => {
                let name = self.declaration_symbol(self.cur_file, f.declaration_name().as_ref());
                let pos = self.pos(f.declaration_name_span());
                let Some(sig) = self.fn_sigs.get(&name).cloned() else {
                    return;
                };
                let function =
                    self.check_function(f, &name, exported, &sig, (None, None), false, pos);
                if let Some(function) = function {
                    self.functions.push(function);
                }
            }
            ast::Declaration::ClassDeclaration(c) if c.type_parameters.is_none() => {
                let name = self.declaration_symbol(self.cur_file, c.declaration_name().as_ref());
                if let Some(&id) = self.class_ids.get(&name) {
                    let first = self.globals.len();
                    self.check_class_body(id, c, c.declare);
                    self.run_static_initializers(first, facts);
                }
            }
            ast::Declaration::VariableDeclaration(v) => {
                if v.kind == ast::VariableDeclarationKind::Var {
                    let pos = self.pos(v.span);
                    self.reject_subset(
                        RejectionSite::ModuleVarDeclaration,
                        "`var` is not in the language; use `let` or `const`",
                        pos,
                    );
                    return;
                }
                for d in &v.declarations {
                    let ast::BindingPattern::BindingIdentifier(binding) = &d.id else {
                        continue;
                    };
                    let name = self.declaration_symbol(self.cur_file, binding.name.as_ref());
                    let Some(mut sig) = self.global_sigs.get(&name).cloned() else {
                        continue;
                    };
                    let pos = self.pos(binding.span);
                    let mut fx = FnCtx::new(
                        Type::Void,
                        false,
                        None,
                        Evaluation::AtOnce,
                        self.diags.clone(),
                    );
                    facts.enter(&mut fx);
                    let cached = self.finish_initializer(&mut sig.initializer);
                    let init = if let Some(value) = cached {
                        value
                    } else {
                        match &d.init {
                            Some(init) => {
                                fx.with_synthetic_owner(
                                    SyntheticOwnerKind::Initializer(self.pos(init.span())),
                                    |fx| {
                                        let mut e = self.check_expr(init, Some(sig.ty()), fx);
                                        self.require_expr_assignable(
                                            &mut e,
                                            sig.ty(),
                                            fx,
                                            "the initializer",
                                        );
                                        e
                                    },
                                )
                                .0
                            }
                            None => {
                                self.reject_subset(
                                    RejectionSite::ModuleInitializerMissing,
                                    "module-level variables require an initializer",
                                    pos.clone(),
                                );
                                hir::Expr {
                                    pending_work: None,
                                    kind: hir::ExprKind::Null,
                                    ty: Type::Error,
                                    pos: pos.clone(),
                                }
                            }
                        }
                    };
                    let literal_null = matches!(
                        d.init.as_ref().map(super::expr::unparen_expr),
                        Some(ast::Expression::NullLiteral(_))
                    );
                    self.declare_top_level_global(
                        (&super::expr::global_path_key(&name), sig.ty(), sig.mutable),
                        (literal_null, self.pos(v.span).line),
                        &init,
                        &mut fx,
                    );
                    facts.leave(&fx);
                    self.globals.push(hir::Global {
                        symbol: hir::Symbol::from_full_text(name.clone()),
                        name: source_name(&name),
                        ty: sig.ty().clone(),
                        mutable: sig.mutable,
                        init,
                        initializer_index: self.top_level.len(),
                        pos,
                    });
                }
            }
            _ => {}
        }
    }

    /// Gives `fx` the class body that encloses a moved local function
    /// (§207.1 rule 2a). A check of its body reads it for `private` and
    /// `#x` access.
    pub(crate) fn enter_local_function_class(&self, function: &str, fx: &mut FnCtx) {
        let Some((file, class)) = self.local_function_classes.get(function) else {
            return;
        };
        let symbol = self.declaration_symbol(*file, class);
        if let Some(&id) = self.class_ids.get(&symbol) {
            fx.lexical_class = Some(id);
        } else if self.generic_classes.contains_key(&symbol) {
            fx.lexical_template = Some(symbol);
        }
    }

    /// Checks a function body against its resolved signature and builds
    /// the HIR function. Returns `None` for poisoned signatures. A setter
    /// keeps the S100 of `return e` (compiler.md §237 rule 1).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_function(
        &mut self,
        f: &ast::Function,
        name: &str,
        exported: bool,
        sig: &FnSig<'p>,
        this: (Option<Type>, Option<RejectionSite>),
        is_setter: bool,
        pos: Pos,
    ) -> Option<hir::Function> {
        let saved_array_depth = std::mem::replace(&mut self.array_literal_depth, 0);
        let (mut this_ty, missing_this_site) = this;
        let lexical_class = match this_ty.as_ref().map(|ty| self.apparent_type(ty)) {
            Some(Type::Class(id)) => Some(id),
            _ => None,
        };
        let static_this_class = if missing_this_site == Some(RejectionSite::ThisStaticField) {
            let shape = self.apparent_type(this_ty.as_ref().unwrap_or(&Type::Error));
            this_ty = None;
            match shape {
                Type::Class(id) => Some(id),
                _ => None,
            }
        } else {
            None
        };
        let mut fx = FnCtx::new(
            sig.ret.clone(),
            sig.is_generator,
            this_ty,
            Evaluation::Deferred,
            self.diags.clone(),
        );
        fx.lexical_class = lexical_class;
        if lexical_class.is_none() {
            self.enter_local_function_class(name, &mut fx);
        }
        fx.frames[0].missing_this_site = missing_this_site;
        fx.frames[0].static_this_class = static_this_class;
        fx.frames[0].is_async = sig.is_async;
        fx.frames[0].rejects_return_operand = is_setter;
        fx.frames[0].yield_annotated = sig.is_generator && sig.yield_known;
        if sig.is_generator {
            if let Type::Generator(y) = &self.apparent_type(&sig.ret) {
                if sig.yield_known {
                    fx.frames[0].yield_ty = Some((**y).clone());
                }
            }
        }
        let (params, prologue) = self.bind_params(f, sig, &mut fx);
        let body = match &f.body {
            Some(block) => {
                #[cfg(test)]
                super::body_check_cost::record();
                self.reserve_block_declarations(&block.statements, &mut fx);
                let mut out = prologue;
                for s in &block.statements {
                    self.check_stmt(s, &mut fx, &mut out);
                }
                if !sig.is_generator {
                    self.end_tail_enum_switches(&sig.ret, &mut out);
                }
                out
            }
            None => {
                self.reject_subset(
                    if super::rejection_facts::abstract_method(
                        &self.prog.files[self.cur_file].module,
                        f,
                    ) {
                        RejectionSite::AbstractMethodBodyMissing
                    } else if super::rejection_facts::source_ambient_function(
                        &self.prog.files[self.cur_file].module,
                        f,
                    ) {
                        RejectionSite::SourceAmbientFunctionDeclaration
                    } else if super::rejection_facts::has_function_implementation(
                        &self.prog.files[self.cur_file].module,
                        f,
                    ) {
                        RejectionSite::FunctionBodyMissing
                    } else {
                        RejectionSite::FunctionImplementationMissing
                    },
                    "function bodies are required",
                    pos.clone(),
                );
                Vec::new()
            }
        };
        self.report_unhandled_async_origins(&fx, 0);
        let body = if has_dispose_binding(&body) {
            using_scope::structure(body, &mut self.next_using_switch_id)
        } else {
            body
        };
        let adoptions = std::mem::take(&mut fx.adoptions);
        let mut body = self.adoption_epilogue(body, adoptions, &pos);
        self.diags.extend(super::lambda_group::normalize_body(
            &mut body,
            &self.earlier_member_reads,
        ));
        let ret = if sig.is_generator {
            let yield_ty = fx.frames[0].yield_ty.clone().unwrap_or(Type::Void);
            let ret = Type::generator(yield_ty);
            if let Some(entry) = self.fn_sigs.get_mut(name) {
                entry.ret = ret.clone();
                entry.yield_known = true;
            }
            ret
        } else {
            if f.body.is_some()
                && !matches!(self.apparent_type(&sig.ret), Type::Void | Type::Error)
                && super::fallthrough::sequence_can_fall_through(&body)
            {
                if self.apparent_type(&sig.ret).absence() == Some(crate::types::Absence::Undefined)
                {
                    self.reject_subset(
                        RejectionSite::UndefinedResultFallThrough,
                        "a function whose result is `T | undefined` returns with `return undefined;`; control reaches the end of the body",
                        pos.clone(),
                    );
                } else {
                    self.reject_subset(
                        if self.ts_return_coverage(&body) {
                            RejectionSite::FunctionReturnCoverage
                        } else {
                            RejectionSite::FunctionReturnPathMissing
                        },
                        "not all paths return a value",
                        pos.clone(),
                    );
                }
            }
            sig.ret.clone()
        };
        self.array_literal_depth = saved_array_depth;
        Some(hir::Function {
            synthesized_helper: false,
            can_raise: false,
            symbol: hir::Symbol::from_full_text(name),
            name: source_name(name),
            exported,
            is_generator: sig.is_generator,
            is_async: sig.is_async,
            params,
            ret,
            body,
            pos,
        })
    }

    /// Reports each origin from `start` on that its body does not
    /// discharge, at the site of the origin (`compiler.md` §188.1 rule 4).
    pub(in crate::check) fn report_unhandled_async_origins(
        &mut self,
        fx: &FnCtx<'p>,
        start: usize,
    ) {
        let unhandled = fx.async_origins[start..]
            .iter()
            .enumerate()
            .filter(|(_, origin)| !origin.handled)
            .map(|(index, origin)| (start + index, origin.clone()))
            .collect::<Vec<_>>();
        for (id, origin) in unhandled {
            let group = fx.group_origins.contains(&(id as u32));
            let site = if group {
                RejectionSite::TaskGroupUnjoined
            } else {
                origin.rejection_site()
            };
            self.reject_subset(
                site,
                if group {
                    "a task group requires a join in its declaring scope"
                } else {
                    "an async handle is dropped without any await of its completion"
                },
                origin.pos,
            );
        }
    }

    /// Binds the presence parameter of the optional parameter `parameter`
    /// directly after it (compiler.md §406 rule 6). The two HIR defaults
    /// are a zero value and `false`, so an omitted argument is absent.
    fn bind_presence_parameter(
        &mut self,
        parameter: &ParamSig<'p>,
        pos: &Pos,
        fx: &mut FnCtx<'p>,
        out: &mut Vec<hir::Param>,
    ) {
        if !parameter.optional {
            return;
        }
        let constant = |kind: hir::ExprKind, ty: Type| hir::Expr {
            pending_work: None,
            kind,
            ty,
            pos: pos.clone(),
        };
        if let Some(scope) = fx.scopes.last_mut() {
            scope
                .reference_optional_parameters
                .insert(parameter.name.clone());
        }
        if let Some(value) = out.last_mut() {
            value.default = Some(constant(hir::ExprKind::Zero, value.ty.clone()));
        }
        // compiler.md §416 rule 1: the default is absence without a presence binding.
        if self.apparent_type(parameter.ty()).absence() == Some(crate::types::Absence::Undefined) {
            if let Some(value) = out.last_mut() {
                value.default = Some(constant(hir::ExprKind::Null, value.ty.clone()));
            }
            return;
        }
        let name = super::presence_name(&parameter.name);
        self.declare_local(
            &name,
            Local {
                annotated: true,
                ty: Type::Bool,
                mutable: true,
                async_origins: Default::default(),
                caught: false,
                function_value_required: None,
                assignment: Default::default(),
            },
            pos.clone(),
            fx,
        );
        if let Some(scope) = fx.scopes.last_mut() {
            scope.optional_parameters.insert(parameter.name.clone());
        }
        let mut presence = hir::Param::new(name, Type::Bool, pos.clone());
        presence.default = Some(constant(hir::ExprKind::Bool(false), Type::Bool));
        out.push(presence);
    }

    /// Declares parameters as locals and checks default values. Answers
    /// with the parameters and the statements that bind every pattern
    /// parameter at entry (§107.2).
    fn bind_params(
        &mut self,
        f: &ast::Function,
        sig: &FnSig<'p>,
        fx: &mut FnCtx<'p>,
    ) -> (Vec<hir::Param>, Vec<hir::Stmt>) {
        let saved_default = std::mem::replace(&mut fx.parameter_default, true);
        let mut out = Vec::new();
        let mut patterns = Vec::new();
        let source_parameters = function_parameters(f, self.prog.allocator);
        for (i, p) in source_parameters.iter().enumerate() {
            let Some(ps) = sig.params.get(i) else { break };
            let pos = self.pos(p.span);
            let mut initializer = ps.initializer.clone();
            let default = if let Some(value) =
                self.finish_parameter_initializer(&mut initializer, ps.ty())
            {
                Some(value)
            } else {
                p.initializer.as_ref().map(|a| {
                    fx.with_synthetic_owner(
                        SyntheticOwnerKind::Initializer(self.pos(a.span())),
                        |fx| {
                            let mut e = self.check_expr(a, Some(ps.ty()), fx);
                            self.require_expr_assignable(&mut e, ps.ty(), fx, "the default value");
                            e
                        },
                    )
                    .0
                })
            };
            if let Some(scope) = fx.scopes.last_mut() {
                scope.parameter_names.insert(ps.name.clone());
            }
            let origins = default
                .as_ref()
                .map_or_else(Default::default, |value| self.expr_async_origins(value, fx));
            let async_origins = fx.parameter_default_origins(origins, &out);
            self.declare_local(
                &ps.name,
                Local {
                    annotated: ps.annotated,
                    ty: ps.ty().clone(),
                    mutable: true,
                    async_origins,
                    caught: false,
                    function_value_required: None,
                    assignment: Default::default(),
                },
                pos.clone(),
                fx,
            );
            out.push(hir::Param {
                optional: ps.optional,
                escape_kind: crate::hir::EscapeKind::None,
                default_can_raise: false,
                name: ps.name.clone(),
                ty: ps.ty().clone(),
                default,
                foreign_provenance: None,
                pos: pos.clone(),
            });
            self.bind_presence_parameter(ps, &pos, fx, &mut out);
            patterns.push((ps.clone(), p.pattern.clone_in(self.prog.allocator)));
        }
        fx.parameter_default = saved_default;
        let prologue = self.bind_parameter_patterns(patterns, f.params.rest.as_deref(), fx);
        (out, prologue)
    }

    /// Checks field initializers, the constructor, and methods (pass C).
    pub(crate) fn check_class_body(&mut self, id: ClassId, class: &ast::Class, declared: bool) {
        if self.classes[id.0].is_descriptor {
            return;
        }
        self.decide_class_parameters(id);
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
        let this_ty = Type::Class(id);
        let definite_uninitialized: HashSet<String> = class
            .body
            .body
            .iter()
            .filter_map(|member| {
                let ast::ClassElement::PropertyDefinition(prop) = member else {
                    return None;
                };
                let ast::PropertyKey::StaticIdentifier(name) = &prop.key else {
                    return None;
                };
                (prop.definite && prop.value.is_none() && !prop.r#static)
                    .then(|| name.name.to_string())
            })
            .collect();
        let mut earlier_initialized_fields = HashSet::new();
        let mut checked_read_accessors = HashSet::new();
        let mut checked_write_accessors = HashSet::new();
        for member in &class.body.body {
            match member {
                ast::ClassElement::PropertyDefinition(prop) => {
                    let ast::PropertyKey::StaticIdentifier(key) = &prop.key else {
                        continue;
                    };
                    if prop.r#static {
                        let name = key.name.to_string();
                        let Some(mut signature) =
                            self.class_sigs[id.0].static_fields.get(&name).cloned()
                        else {
                            continue;
                        };
                        let pos = self.pos(key.span);
                        let mut fx = FnCtx::new(
                            Type::Void,
                            false,
                            None,
                            Evaluation::AtOnce,
                            self.diags.clone(),
                        );
                        fx.lexical_class = Some(id);
                        fx.frames[0].missing_this_site = Some(RejectionSite::ThisStaticField);
                        let cached = self.finish_initializer(&mut signature.initializer);
                        let init = if let Some(value) = cached {
                            value
                        } else {
                            match &prop.value {
                                Some(value) => {
                                    fx.with_synthetic_owner(
                                        SyntheticOwnerKind::Initializer(self.pos(value.span())),
                                        |fx| {
                                            let mut expression =
                                                self.check_expr(value, Some(signature.ty()), fx);
                                            self.require_expr_assignable(
                                                &mut expression,
                                                signature.ty(),
                                                fx,
                                                "the static field initializer",
                                            );
                                            expression
                                        },
                                    )
                                    .0
                                }
                                None => {
                                    self.reject_subset(
                                        RejectionSite::StaticFieldInitializerMissing,
                                        "static fields require an initializer",
                                        pos.clone(),
                                    );
                                    hir::Expr {
                                        pending_work: None,
                                        kind: hir::ExprKind::Null,
                                        ty: Type::Error,
                                        pos: pos.clone(),
                                    }
                                }
                            }
                        };
                        self.globals.push(hir::Global {
                            symbol: hir::Symbol::from_full_text(static_member_symbol(
                                id,
                                &self.classes[id.0].name,
                                &name,
                            )),
                            name: format!("{}.{}", self.classes[id.0].name, source_name(&name)),
                            ty: signature.ty().clone(),
                            mutable: signature.mutable,
                            init,
                            initializer_index: self.top_level.len(),
                            pos,
                        });
                        continue;
                    }
                    let Some(value) = &prop.value else { continue };
                    let field_ty = self.classes[id.0]
                        .fields
                        .iter()
                        .find(|f| f.name == key.name.as_ref())
                        .map(|f| f.ty.clone());
                    let Some(field_ty) = field_ty else { continue };
                    let cached = if prop.type_annotation.is_none() {
                        let mut initializer = self.class_sigs[id.0]
                            .fields
                            .get(key.name.as_ref())
                            .and_then(|sig| sig.initializer.clone());
                        self.finish_initializer(&mut initializer)
                    } else {
                        None
                    };
                    let e = if let Some(value) = cached {
                        value
                    } else {
                        let mut fx = self
                            .initializer_context
                            .get_or_insert_with(|| {
                                FnCtx::new(
                                    Type::Void,
                                    false,
                                    None,
                                    Evaluation::Deferred,
                                    self.diags.clone(),
                                )
                            })
                            .clone();
                        fx.lexical_class = Some(id);
                        fx.field_initializer = Some(super::field_initializer::FieldInitializer {
                            class_type: this_ty.clone(),
                            earlier: earlier_initialized_fields.clone().into(),
                            definite_uninitialized: definite_uninitialized.clone().into(),
                            write: false,
                        });
                        fx.with_synthetic_owner(
                            SyntheticOwnerKind::Initializer(self.pos(value.span())),
                            |fx| {
                                let mut e = self.check_expr(value, Some(&field_ty), fx);
                                self.require_expr_assignable(
                                    &mut e,
                                    &field_ty,
                                    fx,
                                    "the field initializer",
                                );
                                e
                            },
                        )
                        .0
                    };
                    if let Some(field) = self.classes[id.0]
                        .fields
                        .iter_mut()
                        .find(|f| f.name == key.name.as_ref())
                    {
                        field.init = Some(e);
                        earlier_initialized_fields.insert(key.name.to_string());
                    }
                }
                ast::ClassElement::MethodDefinition(ctor)
                    if ctor.kind == ast::MethodDefinitionKind::Constructor =>
                {
                    let Some(params) = self.class_sigs[id.0].ctor.clone() else {
                        continue;
                    };
                    let pos = self.pos(ctor.span);
                    let sig = FnSig {
                        result_template: None,
                        generic: false,
                        params,
                        ret: Type::Void,
                        is_generator: false,
                        is_async: false,
                        yield_known: true,
                    };
                    let mut fx = FnCtx::new(
                        Type::Void,
                        false,
                        Some(this_ty.clone()),
                        Evaluation::Deferred,
                        self.diags.clone(),
                    );
                    fx.lexical_class = Some(id);
                    fx.constructor_body = true;
                    fx.frames[0].rejects_return_operand = true;
                    fx.frames[0].super_call_available = class.heritage.is_some();
                    fx.parameter_default = true;
                    let mut hir_params = Vec::new();
                    let mut patterns = Vec::new();
                    for (i, param) in ctor.value.params.items.iter().enumerate() {
                        let Some(ps) = sig.params.get(i) else { break };
                        let mut initializer = ps.initializer.clone();
                        let default = if let Some(value) =
                            self.finish_parameter_initializer(&mut initializer, ps.ty())
                        {
                            Some(value)
                        } else {
                            param.initializer.as_ref().map(|a| {
                                fx.with_synthetic_owner(
                                    SyntheticOwnerKind::Initializer(self.pos(a.span())),
                                    |fx| self.check_expr(a, Some(ps.ty()), fx),
                                )
                                .0
                            })
                        };
                        let param_pos = self.pos(param.span);
                        let origins = default.as_ref().map_or_else(Default::default, |value| {
                            self.expr_async_origins(value, &fx)
                        });
                        let async_origins = fx.parameter_default_origins(origins, &hir_params);
                        self.declare_local(
                            &ps.name,
                            Local {
                                annotated: ps.annotated,
                                ty: ps.ty().clone(),
                                mutable: true,
                                async_origins,
                                caught: false,
                                function_value_required: None,
                                assignment: Default::default(),
                            },
                            param_pos.clone(),
                            &mut fx,
                        );
                        hir_params.push(hir::Param {
                            optional: ps.optional,
                            escape_kind: crate::hir::EscapeKind::None,
                            default_can_raise: false,
                            name: ps.name.clone(),
                            ty: ps.ty().clone(),
                            default,
                            foreign_provenance: None,
                            pos: param_pos.clone(),
                        });
                        self.bind_presence_parameter(ps, &param_pos, &mut fx, &mut hir_params);
                        patterns.push((ps.clone(), param.pattern.clone_in(self.prog.allocator)));
                    }
                    fx.parameter_default = false;
                    let mut body = self.bind_parameter_patterns(
                        patterns,
                        ctor.value.params.rest.as_deref(),
                        &mut fx,
                    );
                    if let Some(block) = &ctor.value.body {
                        self.reserve_block_declarations(&block.statements, &mut fx);
                        for s in &block.statements {
                            self.check_stmt(s, &mut fx, &mut body);
                        }
                    }
                    self.report_unhandled_async_origins(&fx, 0);
                    if has_dispose_binding(&body) {
                        body = using_scope::structure(body, &mut self.next_using_switch_id);
                    }
                    self.diags.extend(super::lambda_group::normalize_body(
                        &mut body,
                        &self.earlier_member_reads,
                    ));
                    self.classes[id.0].ctor = Some(hir::Function {
                        synthesized_helper: false,
                        can_raise: false,
                        symbol: hir::Symbol::from_full_text("constructor"),
                        name: "constructor".to_string(),
                        exported: false,
                        is_generator: false,
                        is_async: false,
                        params: hir_params,
                        ret: Type::Void,
                        body,
                        pos,
                    });
                }
                ast::ClassElement::MethodDefinition(method) => {
                    let (mut name, pos) = match &method.key {
                        ast::PropertyKey::StaticIdentifier(key) => {
                            (key.name.to_string(), self.pos(key.span))
                        }
                        key if is_dispose_method_key(key) => {
                            (hir::DISPOSE_METHOD_NAME.to_string(), self.pos(method.span))
                        }
                        _ => continue,
                    };
                    match method.kind {
                        ast::MethodDefinitionKind::Constructor => continue,
                        ast::MethodDefinitionKind::Get => {
                            let has_accessor = if method.r#static {
                                self.class_sigs[id.0].has_static_accessor(&name)
                            } else {
                                self.class_sigs[id.0].has_accessor(&name)
                            };
                            if !has_accessor
                                || !checked_read_accessors.insert((method.r#static, name.clone()))
                            {
                                continue;
                            }
                        }
                        ast::MethodDefinitionKind::Set => {
                            if !checked_write_accessors.insert((method.r#static, name.clone())) {
                                continue;
                            }
                            name.push('=');
                        }
                        ast::MethodDefinitionKind::Method => {
                            let has_accessor = if method.r#static {
                                self.class_sigs[id.0].has_static_accessor(&name)
                            } else {
                                self.class_sigs[id.0].has_accessor(&name)
                            };
                            if has_accessor {
                                continue;
                            }
                            // §82.4 rule 3: a template has no body of its
                            // own. `instantiate_method` checks each
                            // instance at its first call.
                            if self.class_sigs[id.0].has_generic_method(&name, method.r#static) {
                                continue;
                            }
                        }
                    }
                    let sig = if method.r#static {
                        self.class_sigs[id.0].static_methods.get(&name).cloned()
                    } else {
                        self.class_sigs[id.0].methods.get(&name).cloned()
                    };
                    let Some(sig) = sig else {
                        continue;
                    };
                    let function_name = if method.r#static {
                        static_member_symbol(id, &self.classes[id.0].name, &name)
                    } else {
                        name.clone()
                    };
                    if let Some(func) = self.check_function(
                        &method.value,
                        &function_name,
                        false,
                        &sig,
                        (
                            Some(this_ty.clone()),
                            method.r#static.then_some(RejectionSite::ThisStaticField),
                        ),
                        method.kind == ast::MethodDefinitionKind::Set,
                        pos,
                    ) {
                        if method.r#static {
                            self.functions.push(func);
                        } else {
                            self.classes[id.0].methods.push(func);
                        }
                    }
                }
                _ => {}
            }
        }
        self.require_field_values(id, class, declared);
    }

    /// compiler.md §108.1: a declared field carries a value before the
    /// constructor returns. A field with no initializer is assigned at
    /// the constructor's top level, or the class is rejected at the
    /// field. A `!` assertion does not satisfy the rule. Rule 3 keeps a
    /// mirror field, a `@Descriptor` member, and a static field outside:
    /// a mirror class and a `declare class` have no constructor body, a
    /// `@Descriptor` class never reaches this pass, and a static field
    /// is a global with S100's own initializer rule. An instance of a
    /// generic template inherits the template's ambient status, so an
    /// ambient template stays outside the rule.
    ///
    /// The rule reads the constructor's top level only, and a top-level
    /// assignment counts only when no statement before it holds a
    /// `return` (rule 2). The diagnostic distinguishes four shapes,
    /// because §79 rule 4 pairs each with its measured `tsc` class: a
    /// field that no statement assigns (`tsc` answers TS2564), a `!`
    /// field (`tsc` accepts), a field assigned only inside a nested
    /// statement (`tsc` follows definite assignment; this rule does
    /// not), and a field whose top-level assignment stands after a
    /// statement that holds a `return` (`tsc` answers TS2564).
    fn require_field_values(&mut self, id: ClassId, class: &ast::Class, declared: bool) {
        if declared || self.classes[id.0].is_boundary {
            return;
        }
        let mut spellings: HashMap<String, FieldSpelling> = HashMap::new();
        for member in &class.body.body {
            let ast::ClassElement::PropertyDefinition(prop) = member else {
                continue;
            };
            let ast::PropertyKey::StaticIdentifier(key) = &prop.key else {
                continue;
            };
            if !prop.r#static {
                spellings.insert(
                    key.name.to_string(),
                    FieldSpelling {
                        declared: prop.declare,
                        abstract_member: (prop.r#type
                            == ast::PropertyDefinitionType::TSAbstractPropertyDefinition),
                        definite: prop.definite,
                        optional: prop.optional,
                        // The declared text, not the resolved type: a
                        // generic template declares `T`, and the advice
                        // is written into the template.
                        declared_type: prop.type_annotation.as_ref().and_then(|annotation| {
                            self.prog.snippet(annotation.type_annotation.span())
                        }),
                    },
                );
            }
        }
        let (top_level, anywhere, after_return) = match &self.classes[id.0].ctor {
            Some(ctor) => {
                let mut top_level = HashSet::new();
                let mut after_return = HashSet::new();
                let mut left = false;
                for statement in &ctor.body {
                    if let Some(name) = this_field_assignment(statement) {
                        if left {
                            after_return.insert(name.to_string());
                        } else {
                            top_level.insert(name.to_string());
                        }
                    }
                    left = left || leaves_the_function(statement);
                }
                let mut anywhere = HashSet::new();
                for statement in &ctor.body {
                    collect_this_field_assignments(hir::HirChild::Stmt(statement), &mut anywhere);
                }
                (top_level, anywhere, after_return)
            }
            None => (HashSet::new(), HashSet::new(), HashSet::new()),
        };
        let class_name = self.classes[id.0].name.clone();
        let unassigned: Vec<(String, Type, Pos)> = self.classes[id.0]
            .fields
            .iter()
            .filter(|field| field.init.is_none() && self.apparent_type(&field.ty) != Type::Error)
            .map(|field| (field.name.clone(), field.ty.clone(), field.pos.clone()))
            .collect();
        for (name, ty, pos) in unassigned {
            let spelling = spellings.get(&name).cloned().unwrap_or_default();
            if spelling.abstract_member || spelling.optional || top_level.contains(&name) {
                continue;
            }
            // `…` names no field, so the advice never reads as an
            // assignment of the field to itself.
            let declared = spelling
                .declared_type
                .unwrap_or_else(|| self.type_name(&ty));
            let spellings = format!(
                "write `{name}: {declared} = …`, or assign `this.{name} = …` at the top level \
                 of the constructor"
            );
            let assigned_on_exit = self.classes[id.0].ctor.as_ref().is_some_and(|ctor| {
                super::assignment_flow::field_on_normal_exit(self, &ctor.body, &name)
            });
            if spelling.definite {
                self.reject_subset(
                    RejectionSite::FieldDefiniteAssertionUnassigned,
                    format!(
                        "field `{name}` of `{class_name}` asserts with `!` a value that nothing \
                         assigns at the constructor's top level; {spellings}"
                    ),
                    pos,
                );
            } else if after_return.contains(&name) {
                self.reject_subset(
                    if assigned_on_exit {
                        RejectionSite::FieldAssignmentAfterUnreachableReturn
                    } else {
                        RejectionSite::FieldAssignmentAfterReturnUnassignedExit
                    },
                    format!(
                        "field `{name}` of `{class_name}` is assigned at the constructor's top \
                         level after a statement that holds a `return`, so the constructor can \
                         return before the assignment; {spellings}, \
                         before every statement that holds a `return`"
                    ),
                    pos,
                );
            } else if anywhere.contains(&name) {
                self.reject_subset(
                    if assigned_on_exit {
                        RejectionSite::FieldAssignmentNestedEveryNormalExit
                    } else {
                        RejectionSite::FieldAssignmentNestedUnassignedExit
                    },
                    format!(
                        "field `{name}` of `{class_name}` is assigned inside a nested statement \
                         of the constructor, not at its top level; {spellings}"
                    ),
                    pos,
                );
            } else {
                self.reject_subset(
                    if spelling.declared {
                        RejectionSite::DeclaredFieldWithoutValue
                    } else if assigned_on_exit {
                        RejectionSite::FieldAssignmentMissingNoNormalExit
                    } else {
                        RejectionSite::FieldAssignmentMissingUnassignedExit
                    },
                    format!(
                        "field `{name}` of `{class_name}` has no initializer, and no constructor \
                         statement assigns it; {spellings}"
                    ),
                    pos,
                );
            }
        }
        self.check_this_in_assignment_prefix(id, &spellings);
    }

    /// compiler.md §108.4 rule 6: `this` inside the constructor's
    /// assignment prefix appears in two forms only. Form (a) is the
    /// target of `this.f = …`, at any depth. Form (b) is a read `this.g`
    /// of a field that holds a value at that statement.
    ///
    /// The assignment prefix is the constructor's parameter defaults,
    /// followed by top-level statements through the first statement after
    /// which every rule-1 field holds a value. A field
    /// holds a value when it has an initializer, or when a top-level
    /// statement earlier in the prefix assigns it. That is rule 2's
    /// notion: a nested assignment does not count, and the statement's
    /// own target does not count. A class with no rule-1 field has an
    /// empty prefix, and after the prefix every rule-1 field holds a
    /// value.
    ///
    /// Site A is a read of a field that holds no value. Stock `tsc`
    /// answers TS2565 for some forms; accepted forms also reach this site,
    /// so section 154 requires its variant. Site B is a method or accessor
    /// call on `this`, or
    /// `this` as a value; `tsc` accepts those, because its
    /// definite-assignment analysis does not follow a call.
    fn check_this_in_assignment_prefix(
        &mut self,
        id: ClassId,
        spellings: &HashMap<String, FieldSpelling>,
    ) {
        let rule_one_fields: Vec<String> = self.classes[id.0]
            .fields
            .iter()
            .filter(|field| field.init.is_none() && self.apparent_type(&field.ty) != Type::Error)
            .filter(|field| !spellings.get(&field.name).is_some_and(|s| s.optional))
            .map(|field| field.name.clone())
            .collect();
        if rule_one_fields.is_empty() {
            return;
        }
        let mut held: HashSet<String> = self.classes[id.0]
            .fields
            .iter()
            .map(|field| field.name.clone())
            .filter(|name| !rule_one_fields.contains(name))
            .collect();
        let Some(ctor) = self.classes[id.0].ctor.as_ref() else {
            return;
        };
        let mut collected: Vec<PrefixViolation> = Vec::new();
        let mut found = Vec::new();
        let mut receiver_lambdas = HashMap::new();
        for parameter in &ctor.params {
            if let Some(default) = &parameter.default {
                prefix_this_violations(hir::HirChild::Expr(default), &held, &mut found);
                super::receiver_capture::collect(
                    hir::HirChild::Expr(default),
                    &mut receiver_lambdas,
                    &mut found,
                );
                receiver_lambdas.insert(
                    parameter.name.clone(),
                    super::receiver_capture::carries_receiver(default, &receiver_lambdas),
                );
            }
        }
        record_prefix_violations(found, &rule_one_fields, &held, &mut collected);
        // The prefix ends with the first top-level statement after which
        // every rule-1 field holds a value. If no statement completes the
        // set, the prefix is the whole constructor and rule 1 reports as
        // well.
        for statement in &ctor.body {
            let mut found = Vec::new();
            prefix_this_violations(hir::HirChild::Stmt(statement), &held, &mut found);
            super::receiver_capture::collect(
                hir::HirChild::Stmt(statement),
                &mut receiver_lambdas,
                &mut found,
            );
            record_prefix_violations(found, &rule_one_fields, &held, &mut collected);
            if let Some(name) = this_field_assignment(statement) {
                held.insert(name.to_string());
            }
            if rule_one_fields.iter().all(|field| held.contains(field)) {
                break;
            }
        }
        let assigned_reads: Vec<bool> = collected
            .iter()
            .map(|violation| match &violation.kind {
                PrefixThis::Read(name) => super::assignment_flow::field_held_before_read(
                    self,
                    &ctor.body,
                    name,
                    &violation.pos,
                ),
                _ => false,
            })
            .collect();
        let class_name = self.classes[id.0].name.clone();
        for (violation, flow_assigned) in collected.into_iter().zip(assigned_reads) {
            let PrefixViolation {
                pos,
                kind,
                first_missing,
                other_missing,
            } = violation;
            let (use_site, advice) = match kind {
                PrefixThis::Read(name) => {
                    self.reject_subset(
                        if spellings
                            .get(&name)
                            .is_some_and(|spelling| spelling.definite)
                        {
                            RejectionSite::ConstructorDefiniteFieldReadBeforeAssignment
                        } else if flow_assigned {
                            RejectionSite::ConstructorFieldReadAfterNestedAssignment
                        } else {
                            RejectionSite::ConstructorFieldReadUnassigned
                        },
                        format!(
                            "`this.{name}` reads field `{name}` of `{class_name}` before the \
                             constructor assigns it at its top level; move the read after \
                             `this.{name} = …`, or give `{name}` an initializer"
                        ),
                        pos,
                    );
                    continue;
                }
                PrefixThis::Call => ("calls a member of `this`", "call"),
                PrefixThis::Value => ("uses `this` as a value", "use"),
            };
            let named = field_list(&first_missing, &other_missing);
            self.reject_subset(
                RejectionSite::ConstructorThisBeforeFieldValues,
                format!(
                    "the constructor of `{class_name}` {use_site} before {} {} a value; move the \
                     {advice} after {}, or {}",
                    named.subject, named.verb, named.assignments, named.initializers
                ),
                pos,
            );
        }
    }
}
