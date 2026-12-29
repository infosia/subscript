use super::*;
pub use crate::raise_sites::FunctionLookup;

impl Expr {
    /// The ordered trap sites owned directly by this operation.
    ///
    /// Sites in child expressions are carried by those children and occur
    /// where normal evaluation reaches them. This method is the single HIR
    /// policy used by both lowering tiers; neither backend decides whether
    /// a call, literal, cast, or index operation is checked.
    #[must_use]
    #[cfg(test)]
    pub fn trap_sites(&self, module: &Module) -> Vec<TrapSite> {
        self.trap_sites_for_reload(module, false)
    }

    /// Derives operation sites for the selected compile mode (compiler.md §121.1).
    /// Reload calls carry raise sites even when their callees cannot raise.
    #[must_use]
    #[cfg(test)]
    pub fn trap_sites_for_reload(&self, module: &Module, reload: bool) -> Vec<TrapSite> {
        self.trap_sites_with_lookup(&FunctionLookup::new(module), reload)
    }

    /// Derives operation sites with a shared function table.
    #[must_use]
    pub fn trap_sites_with_lookup(
        &self,
        module: &FunctionLookup<'_>,
        reload: bool,
    ) -> Vec<TrapSite> {
        use BinOp as B;
        use ExprKind as K;

        let allocation = |pos: &Pos| TrapSite::Allocation { pos: pos.clone() };
        let call = |pos: &Pos| TrapSite::Call { pos: pos.clone() };
        let lifetime = |pos: &Pos| TrapSite::DevOnlyLifetime {
            operand: LifetimeOperand::Receiver,
            pos: pos.clone(),
        };
        let handle_classes = module.handle_classes();
        // Fact filter: can dereferencing this value observe a freed Context allocation?
        let reference_value = |ty: &Type| {
            ty.handle_kind(handle_classes)
                .is_some_and(HandleKind::needs_lifetime_trap)
        };
        let value_box_store = |stored: &Type, value: &Type| {
            matches!(stored, Type::Nullable(inner, _)
            if matches!(inner.as_ref(), Type::Class(class)
                if value == &Type::Class(*class)
                    && module.module().classes.get(class.0).is_some_and(|definition| {
                        definition.is_value
                    })))
        };
        let embedded_header_store = |stored: &Type, value: &Expr| {
            let Type::Nullable(inner, _) = stored else {
                return false;
            };
            let Type::Class(header) = inner.as_ref() else {
                return false;
            };
            let K::Field { obj, name } = &value.kind else {
                return false;
            };
            let Type::Class(extension) = obj.ty else {
                return false;
            };
            let nullable =
                Type::Nullable(Box::new(Type::Class(*header)), crate::types::Absence::Null);
            let linked = module.module().classes.iter().any(|class| {
                class.is_boundary && class.fields.iter().any(|field| field.ty == nullable)
            }) || module.module().foreign_fns.iter().any(|function| {
                function
                    .params
                    .iter()
                    .any(|parameter| parameter.ty == nullable)
            });
            module
                .module()
                .classes
                .get(extension.0)
                .filter(|class| class.is_value && class.is_boundary)
                .and_then(|class| class.fields.first())
                .is_some_and(|field| {
                    field.name == *name && field.ty == Type::Class(*header) && linked
                })
        };
        let index_site = |target: &Expr, write: bool| {
            let K::Index { checked, .. } = &target.kind else {
                return None;
            };
            if !*checked {
                return None;
            }
            Some(if write {
                TrapSite::IndexWrite {
                    pos: target.pos.clone(),
                }
            } else {
                TrapSite::IndexRead {
                    pos: target.pos.clone(),
                }
            })
        };

        let declared = match &self.kind {
            K::Global(name, _) => module
                .module()
                .globals
                .iter()
                .find(|global| global.symbol == *name)
                .map(|global| &global.ty),
            K::Field { obj, name } => declared_field_type(&obj.ty, name, &module.module().classes),
            K::BoxValue(_)
            | K::Cast(_)
            | K::Local(..)
            | K::This
            | K::Int(_)
            | K::Float(_)
            | K::Bool(_)
            | K::Str(_)
            | K::Null
            | K::FuncRef(_)
            | K::LambdaMember(_)
            | K::EnumMember { .. }
            | K::Unary { .. }
            | K::Binary { .. }
            | K::AbsenceTest { .. }
            | K::Assign { .. }
            | K::Call { .. }
            | K::New { .. }
            | K::DescriptorLit { .. }
            | K::Zero
            | K::Unassigned
            | K::RawNew { .. }
            | K::Length(_)
            | K::Index { .. }
            | K::ArrayLit(_)
            | K::ArraySpreadLit(_)
            | K::Template(_)
            | K::Lambda { .. }
            | K::Yield(_)
            | K::AsyncSuspend
            | K::AsyncCall { .. }
            | K::AsyncHandleCreate { .. }
            | K::AsyncHandleAwait(_)
            | K::TaskGroup { .. }
            | K::AsyncAll { .. }
            | K::AsyncHandleTransfer { .. }
            | K::Cond { .. }
            | K::Prefix { .. }
            | K::Seq { .. } => None,
        };
        let narrowed = self.is_shared_location(&module.module().classes)
            && matches!(declared, Some(Type::Nullable(inner, _)) if inner.as_ref() == &self.ty);
        let mut sites = match &self.kind {
            K::BoxValue(_) => vec![allocation(&self.pos)],
            K::Str(_) => vec![allocation(&self.pos)],
            // Section 259: the conversion has the effect of a string literal.
            K::Cast(inner)
                if (self.ty == Type::Str || self.ty == Type::nullable(Type::Str))
                    && (matches!(inner.ty, Type::StringAlias(_))
                        || matches!(&inner.ty, Type::Nullable(ty, _) if matches!(ty.as_ref(), Type::StringAlias(_)))) =>
            {
                vec![allocation(&self.pos)]
            }
            K::Binary { op, left, .. } if *op == B::Add && left.ty == Type::Str => {
                vec![allocation(&self.pos)]
            }
            K::Binary { op, left, .. } if matches!(op, B::Div | B::Rem) && left.ty.is_integer() => {
                vec![TrapSite::DivisionByZero {
                    pos: self.pos.clone(),
                }]
            }
            K::Assign { op, target, .. } => {
                let mut sites = Vec::new();
                if let K::Field { obj, .. } = &target.kind {
                    if reference_value(&obj.ty) {
                        sites.push(lifetime(&obj.pos));
                    }
                }
                if let K::Index { obj, .. } = &target.kind {
                    if matches!(obj.ty, Type::Array(_)) {
                        sites.push(lifetime(&obj.pos));
                    }
                    if matches!((&obj.ty, op), (Type::Array(_), Some(_)))
                        || matches!((&obj.ty, op), (Type::FixedArray(..), Some(_)))
                    {
                        if let Some(site) = index_site(target, false) {
                            sites.push(site);
                        }
                    }
                }
                if matches!(op, Some(B::Add)) && target.ty == Type::Str {
                    sites.push(allocation(&target.pos));
                } else if matches!(op, Some(B::Div | B::Rem)) && target.ty.is_integer() {
                    sites.push(TrapSite::DivisionByZero {
                        pos: target.pos.clone(),
                    });
                }
                if let K::Index { obj, .. } = &target.kind {
                    if matches!(obj.ty, Type::Array(_)) || op.is_none() {
                        if let Some(site) = index_site(target, true) {
                            sites.push(site);
                        }
                    }
                }
                sites
            }
            K::Cast(inner)
                if matches!(self.ty, Type::Class(_))
                    && (matches!(inner.ty, Type::Object)
                        || matches!(&inner.ty, Type::Nullable(ty, _) if **ty == Type::Object)) =>
            {
                let Type::Class(class) = self.ty else {
                    unreachable!()
                };
                vec![
                    TrapSite::NullNarrowing {
                        pos: self.pos.clone(),
                    },
                    lifetime(&self.pos),
                    TrapSite::ClassMismatch {
                        class,
                        pos: self.pos.clone(),
                    },
                ]
            }
            K::Call {
                callee: Callee::Ambient(AmbientFn::Unreachable),
                ..
            } => vec![TrapSite::Unreachable {
                pos: self.pos.clone(),
            }],
            K::Call {
                callee,
                args,
                box_fill,
                ..
            } => {
                let mut sites = Vec::new();
                if matches!(callee, Callee::Regex(RegexFn::Source | RegexFn::Flags)) {
                    sites.push(allocation(&self.pos));
                }
                if *box_fill {
                    sites.push(lifetime(&args[0].pos));
                }
                if matches!(callee, Callee::Ambient(AmbientFn::UnsafeDelete)) {
                    // Function environments require classification before the runtime lookup.
                    // Their call site consumes the trap from the object release.
                    if !args
                        .first()
                        .is_some_and(|argument| matches!(argument.ty, Type::Func(_)))
                    {
                        sites.push(TrapSite::DevOnlyRelease {
                            operand: LifetimeOperand::Argument(0),
                            pos: self.pos.clone(),
                        });
                    }
                    if args.first().is_some_and(|argument| {
                        matches!(&argument.ty,
                        Type::Map(_, value) if value.counted_type().is_some())
                        || matches!(argument.ty, Type::Func(_))
                        || matches!(argument.ty, Type::Class(id) if module.module().classes.get(id.0).is_some_and(|class| class.fields.iter().any(|field| field.ty.counted_type().is_some())))
                    }) {
                        sites.push(call(&self.pos));
                    }
                    return sites;
                }
                if let Callee::Method { recv, name } = callee {
                    if reference_value(&recv.ty) {
                        sites.push(lifetime(&recv.pos));
                    }
                    if name.full_text() == "next" && matches!(recv.ty, Type::Generator(_)) {
                        sites.push(TrapSite::DevReloadOnlyStaleCoroutine {
                            pos: self.pos.clone(),
                        });
                    }
                }
                let operation = operation_signature_target(callee);
                let helper = matches!(callee, Callee::Func(name)
                    if module.module().synthesized_helpers.contains(name));
                let parameter_types = match callee {
                    Callee::Func(name) => module.function(name)
                        .map(|function| {
                            function
                                .params
                                .iter()
                                .map(|parameter| parameter.ty.clone())
                                .collect::<Vec<_>>()
                        }),
                    Callee::Foreign(name) => module.foreign(name)
                        .map(|function| {
                            function
                                .params
                                .iter()
                                .map(|parameter| parameter.ty.clone())
                                .collect::<Vec<_>>()
                        }),
                    Callee::LambdaSelf { signature, .. } => Some(signature.params.clone()),
                    Callee::Value(value) | Callee::NamedLambda { value, .. } => match &value.ty {
                        Type::Func(signature) => Some(signature.params.clone()),
                        _ => None,
                    },
                    Callee::Method { recv, name } => module.method(&recv.ty, name).map(|method| {
                        method.params.iter().map(|parameter| parameter.ty.clone()).collect::<Vec<_>>()
                    }),
                    _ => None,
                }
                .or_else(|| {
                    let (target, prefix) = operation_signature_target(callee)?;
                    let prefix_count = usize::from(prefix.is_some());
                    module.module()
                        .operation_signatures
                        .iter()
                        .find(|signature| {
                            signature.target == target
                                && signature.parameter_types.len() == args.len() + prefix_count
                                && prefix.is_none_or(|prefix| {
                                    signature.parameter_types.first() == Some(prefix)
                                })
                                && signature.parameter_types[prefix_count..]
                                    .iter()
                                    .zip(args)
                                    .all(|(parameter, argument)| {
                                        parameter == &argument.ty
                                            || matches!(parameter, Type::Nullable(inner, _)
                                                if argument.ty == Type::Null || inner.as_ref() == &argument.ty)
                                    })
                        })
                        .map(|signature| signature.parameter_types[prefix_count..].to_vec())
                });
                if operation.is_some() || helper {
                    for (index, argument) in args.iter().enumerate() {
                        let execution_index =
                            index + usize::from(matches!(callee, Callee::Method { .. }));
                        let parameter = parameter_types.as_ref().and_then(|types| types.get(index));
                        let reference = reference_value(&argument.ty)
                            || (argument.ty == Type::Null
                                && parameter.is_some_and(reference_value));
                        if reference
                            && !operation.as_ref().is_some_and(|(target, _)| {
                                target.copies_lifetime_operand(execution_index)
                            })
                        {
                            sites.push(TrapSite::DevOnlyLifetime {
                                operand: LifetimeOperand::Argument(index),
                                pos: argument.pos.clone(),
                            });
                        }
                    }
                }
                let counted_map = matches!(callee, Callee::Map(_))
                    && args.first().map(|argument| &argument.ty).into_iter()
                        .chain(std::iter::once(&self.ty))
                        .any(|ty| matches!(ty, Type::Map(_, value) if value.counted_type().is_some()));
                if callee.has_call_site() || counted_map {
                    sites.push(call(&self.pos));
                }
                if (reload && callee.has_call_site())
                    || crate::raise_sites::call_can_raise(module, callee, args)
                {
                    sites.push(TrapSite::Raise {
                        pos: self.pos.clone(),
                    });
                }
                if let Some(parameter_types) = parameter_types {
                    sites.extend(
                        parameter_types
                            .iter()
                            .zip(args)
                            .filter(|(parameter, argument)| {
                                value_box_store(parameter, &argument.ty)
                                    && (!matches!(callee, Callee::Foreign(_))
                                        || embedded_header_store(parameter, argument))
                            })
                            .map(|(_, argument)| allocation(&argument.pos)),
                    );
                }
                if matches!(callee, Callee::Standard(_)) {
                    sites.push(allocation(&self.pos));
                }
                if let Callee::Foreign(name) = callee {
                    if module.has_completion(name) {
                        sites.push(allocation(&self.pos));
                    }
                    let wire_alias = module
                        .foreign(name)
                        .and_then(|foreign| match foreign.ret {
                            Type::StringAlias(alias) => Some(alias),
                            _ => None,
                        })
                        .filter(|alias| {
                            module
                                .module()
                                .string_aliases
                                .get(alias.0)
                                .is_some_and(|definition| definition.wire_values.is_some())
                        });
                    if let Some(alias) = wire_alias {
                        sites.push(TrapSite::WireEnumValue {
                            alias,
                            pos: self.pos.clone(),
                        });
                    }
                }
                sites
            }
            K::TaskGroup {
                operation: TaskGroupOperation::Create | TaskGroupOperation::Join,
                ..
            } => vec![allocation(&self.pos), call(&self.pos)],
            K::TaskGroup { .. } => vec![call(&self.pos)],
            // §350 rule 7: an empty race traps at the call.
            K::AsyncAll {
                mode: AsyncAggregate::Race,
                ..
            } => vec![allocation(&self.pos), lifetime(&self.pos), call(&self.pos)],
            K::AsyncAll { .. } => vec![allocation(&self.pos), lifetime(&self.pos)],
            K::AsyncCall { callee, .. } | K::AsyncHandleCreate { callee, .. } => {
                let mut sites = Vec::new();
                if let Some(receiver) = callee.receiver() {
                    if reference_value(&receiver.ty) {
                        sites.push(lifetime(&receiver.pos));
                    }
                }
                sites.push(call(&self.pos));
                // compiler.md §116.1 and §121.1: direct awaits use the
                // selected call facts. A held handle raises at its await.
                if matches!(self.kind, K::AsyncCall { .. })
                    && (reload || crate::raise_sites::async_callee_can_raise(module, callee))
                {
                    sites.push(TrapSite::Raise {
                        pos: self.pos.clone(),
                    });
                }
                sites
            }
            // compiler.md §116.1 rule 2: the `await` of a held handle is a
            // raise site.
            K::AsyncHandleAwait(_) => vec![
                TrapSite::DevReloadOnlyStaleCoroutine {
                    pos: self.pos.clone(),
                },
                call(&self.pos),
                TrapSite::Raise {
                    pos: self.pos.clone(),
                },
            ],
            K::New { class, .. } => {
                let Some(def) = module.module().classes.get(class.0) else {
                    return Vec::new();
                };
                let mut sites = Vec::new();
                if !def.is_value {
                    sites.push(allocation(&self.pos));
                }
                if def.ctor.is_some() {
                    sites.push(call(&self.pos));
                }
                if (reload && def.ctor.is_some())
                    || crate::raise_sites::construction_call_can_raise(def)
                {
                    sites.push(TrapSite::Raise {
                        pos: self.pos.clone(),
                    });
                }
                sites
            }
            K::DescriptorLit { .. } => vec![allocation(&self.pos)],
            K::RawNew { .. } => vec![allocation(&self.pos)],
            K::Length(value) => value.statement_read_sites(module.module()),
            K::Field { obj, name } => {
                let mut sites = Vec::new();
                if name == "value"
                    && matches!(&obj.ty, Type::IterResult(value)
                    if !value.zero_is_value(handle_classes, &|id| module.module().classes[id.0].fields.iter().map(|field| &field.ty), &|id| module.module().string_aliases[id.0].wire_values.as_deref()))
                {
                    sites.push(TrapSite::GeneratorDoneValue {
                        pos: self.pos.clone(),
                    });
                }
                if reference_value(&obj.ty) {
                    sites.push(lifetime(&obj.pos));
                }
                if let (Type::StringAlias(alias), Type::Class(class)) = (&self.ty, &obj.ty) {
                    let wire_member = module
                        .module()
                        .classes
                        .get(class.0)
                        .is_some_and(|definition| definition.is_boundary)
                        && module
                            .module()
                            .string_aliases
                            .get(alias.0)
                            .is_some_and(|definition| definition.wire_values.is_some());
                    if wire_member {
                        sites.push(TrapSite::WireEnumValue {
                            alias: *alias,
                            pos: self.pos.clone(),
                        });
                    }
                }
                sites
            }
            K::Index { obj, checked, .. } => {
                let mut sites = Vec::new();
                if matches!(obj.ty, Type::Array(_)) {
                    sites.push(lifetime(&obj.pos));
                }
                if *checked {
                    sites.push(TrapSite::IndexRead {
                        pos: self.pos.clone(),
                    });
                }
                sites
            }
            K::ArrayLit(elems) if matches!(self.ty, Type::Array(_)) => {
                let mut sites = Vec::with_capacity(elems.len() + 1);
                sites.push(allocation(&self.pos));
                sites.extend(elems.iter().map(|elem| allocation(&elem.pos)));
                sites
            }
            K::ArraySpreadLit(elems) => {
                if self.requires_ordered_spread() {
                    let mut sites = vec![allocation(&self.pos)];
                    for elem in elems {
                        sites.push(allocation(&elem.expr.pos));
                        sites.push(lifetime(&elem.expr.pos));
                        if elem.spread.is_none() {
                            continue;
                        }
                        let bulk = !elem.box_value
                            && matches!(
                                &elem.expr.ty,
                                Type::Array(_) | Type::FixedArray(_, _) | Type::Set(_) | Type::Str
                            );
                        if bulk {
                            if matches!(elem.expr.ty, Type::Array(_) | Type::Set(_)) {
                                sites.push(lifetime(&elem.expr.pos));
                            }
                        } else {
                            if reference_value(&elem.expr.ty) {
                                sites.push(lifetime(&elem.expr.pos));
                            }
                            if elem.box_value
                                && !elem
                                    .expr
                                    .ty
                                    .iteration_element()
                                    .is_some_and(|(_, ty)| ty == Type::Null)
                            {
                                sites.push(allocation(&elem.expr.pos));
                            }
                        }
                    }
                    return sites;
                }
                let mut sites = Vec::with_capacity(elems.len() + 1);
                sites.extend(
                    elems
                        .iter()
                        .enumerate()
                        .filter(|(_, element)| {
                            element.spread.is_some() && reference_value(&element.expr.ty)
                        })
                        .map(|(index, element)| TrapSite::DevOnlyLifetime {
                            operand: LifetimeOperand::Argument(index),
                            pos: element.expr.pos.clone(),
                        }),
                );
                sites.push(allocation(&self.pos));
                sites.extend(elems.iter().map(|elem| allocation(&elem.expr.pos)));
                for elem in elems.iter().filter(|elem| elem.box_value) {
                    // Null conversion allocates the output array, but no element box (§433 rule 7).
                    sites.push(allocation(&elem.expr.pos));
                    if !elem
                        .expr
                        .ty
                        .iteration_element()
                        .is_some_and(|(_, ty)| ty == Type::Null)
                    {
                        sites.push(allocation(&elem.expr.pos));
                    }
                    sites.extend([lifetime(&elem.expr.pos), lifetime(&elem.expr.pos)]);
                }
                sites
            }
            K::Template(parts) => {
                if matches!(parts.as_slice(), [TplPart::Expr(expr)] if expr.ty == Type::Str) {
                    Vec::new()
                } else {
                    vec![allocation(&self.pos)]
                }
            }
            K::Int(_)
            | K::Float(_)
            | K::Bool(_)
            | K::Null
            | K::This
            | K::Local(..)
            | K::Global(_, _)
            | K::FuncRef(_)
            | K::LambdaMember(_)
            | K::EnumMember { .. }
            | K::Zero
            | K::Unassigned
            | K::Unary { .. }
            | K::Binary { .. }
            | K::AbsenceTest { .. }
            | K::Cast(_)
            | K::ArrayLit(_)
            | K::Lambda { .. }
            | K::Yield(_)
            | K::AsyncSuspend
            | K::AsyncHandleTransfer { .. }
            | K::Cond { .. }
            | K::Prefix { .. }
            | K::Seq { .. } => Vec::new(),
        };
        if narrowed {
            sites.push(TrapSite::NullNarrowing {
                pos: self.pos.clone(),
            });
        }
        sites
    }
}

pub(super) fn declared_field_type<'a>(
    ty: &Type,
    name: &str,
    classes: &'a [ClassDef],
) -> Option<&'a Type> {
    match ty {
        Type::ConstrainedInstance(instance) => {
            declared_field_type(&instance.instance, name, classes)
        }
        Type::Class(id) => classes
            .get(id.0)
            .and_then(|class| class.fields.iter().find(|field| field.name == name))
            .map(|field| &field.ty),
        Type::Nullable(inner, _) => declared_field_type(inner, name, classes),
        Type::IterResult(_)
        | Type::I8
        | Type::U8
        | Type::I16
        | Type::U16
        | Type::I32
        | Type::U32
        | Type::I64
        | Type::U64
        | Type::F32
        | Type::F64
        | Type::F16
        | Type::Bool
        | Type::Str
        | Type::Date
        | Type::RegExp
        | Type::Void
        | Type::Null
        | Type::TaskGroup
        | Type::Object
        | Type::Enum(_)
        | Type::StringAlias(_)
        | Type::FixedArray(..)
        | Type::Array(_)
        | Type::Map(..)
        | Type::Set(_)
        | Type::Worker(..)
        | Type::Inbox(_)
        | Type::Outbox(_)
        | Type::Func(_)
        | Type::Generator(_)
        | Type::AsyncHandle(_)
        | Type::Error => None,
        // §143: no type parameter reaches the HIR.
        Type::TypeParameter(_)
        | Type::Interface(_)
        | Type::GenericNumber
        | Type::GenericUnion(_) => None,
    }
}
