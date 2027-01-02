use super::*;
use crate::check::rejection::RejectionSite;

impl<'p> Checker<'p> {
    /// Renders a type with real class/enum names, for messages.
    pub(crate) fn type_name(&self, ty: &Type) -> String {
        crate::types::display_type(
            ty,
            &|id| {
                self.classes
                    .get(id.0)
                    .map(|c| {
                        // compiler.md §135.1: an opaque type is named by its
                        // type parameter and takes no part in the
                        // disambiguation of class names.
                        let opaque =
                            |index: usize| self.opaque_params.contains_key(&ClassId(index));
                        hir::declaration_label(
                            &c.name,
                            &c.pos,
                            !opaque(id.0)
                                && self.classes.iter().enumerate().any(|(index, other)| {
                                    // compiler.md §140: instances of one template share one declaration.
                                    let declaration = |index| {
                                        self.instance_arguments
                                            .get(&ClassId(index))
                                            .map(|(key, _)| key.as_str())
                                            .unwrap_or_else(|| {
                                                self.classes[index].symbol.full_text()
                                            })
                                    };
                                    other.name == c.name
                                        && !opaque(index)
                                        && declaration(index) != declaration(id.0)
                                }),
                        )
                    })
                    .unwrap_or_else(|| format!("<class #{}>", id.0))
            },
            &|id| {
                self.enums
                    .get(id.0)
                    .map(|e| {
                        hir::declaration_label(
                            &e.name,
                            &e.pos,
                            self.enums
                                .iter()
                                .filter(|other| other.name == e.name)
                                .count()
                                > 1,
                        )
                    })
                    .unwrap_or_else(|| format!("<enum #{}>", id.0))
            },
            &|id| {
                self.string_aliases
                    .get(id.0)
                    .map(|alias| alias.name.clone())
                    .unwrap_or_else(|| format!("<string alias #{}>", id.0))
            },
        )
    }

    pub(crate) fn is_value_class(&self, ty: &Type) -> bool {
        matches!(&self.apparent_type(ty), Type::Class(id) if self.classes[id.0].is_value)
    }

    /// True for a type that is inline in its binding: a value class or a
    /// `FixedArray` (C2).
    pub(crate) fn is_inline_value_type(&self, ty: &Type) -> bool {
        self.is_value_class(ty) || matches!(self.apparent_type(ty), Type::FixedArray(..))
    }

    pub(crate) fn is_reference_class(&self, ty: &Type) -> bool {
        self.apparent_type(ty)
            .uses_reference_identity(&self.type_handle_classes)
    }

    /// The Q24 hash/equality kind of a key, or `None` outside the
    /// whitelist.
    pub(crate) fn assoc_key_kind(&self, ty: &Type) -> Option<hir::AssocKeyKind> {
        hir::AssocKeyKind::of(ty, &|id| {
            self.classes.get(id.0).is_some_and(|class| class.is_value)
        })
    }

    /// Structural assignability under nominal semantics: exact type
    /// equality plus the decided widenings (`null`/`T` into `T | null`,
    /// reference classes into the boundary-opaque `object`).
    pub(crate) fn assignable(&self, from: &Type, to: &Type) -> bool {
        self.assignable_through_constraints(
            &from.instance_type(),
            &to.instance_type(),
            &mut Vec::new(),
        )
    }

    fn assignable_through_constraints(
        &self,
        from: &Type,
        to: &Type,
        seen: &mut Vec<usize>,
    ) -> bool {
        if matches!(from, Type::Error) || matches!(to, Type::Error) {
            return true;
        }
        if matches!((from, to), (Type::TypeParameter(a), Type::TypeParameter(b)) if a.identity == b.identity)
        {
            return true;
        }
        if from == to {
            return true;
        }
        if let Type::GenericUnion(members) = from {
            return members
                .iter()
                .all(|member| self.assignable_through_constraints(member, to, seen));
        }
        if let Type::GenericUnion(members) = to {
            return members
                .iter()
                .any(|member| self.assignable_through_constraints(from, member, seen));
        }
        if self.instance_restriction(opaque::InstanceRestriction::SizedNumeric, from) {
            let mut source = self.apparent_type(from);
            let mut target = to;
            loop {
                match (&source, target) {
                    (Type::Array(a), Type::Array(b)) => {
                        source = self.apparent_type(a);
                        target = b;
                    }
                    (Type::FixedArray(a, n), Type::FixedArray(b, m)) if n == m => {
                        source = self.apparent_type(a);
                        target = b;
                    }
                    _ => break,
                }
            }
            if (source.is_numeric() || matches!(source, Type::GenericNumber | Type::Enum(_)))
                && target.is_numeric()
            {
                return true;
            }
        }
        if from.is_numeric() && matches!(to, Type::GenericNumber) {
            return true;
        }
        if let Type::TypeParameter(parameter) = from {
            if seen.contains(&parameter.identity) {
                return false;
            }
            seen.push(parameter.identity);
            let result = self.direct_constraint(parameter).is_some_and(|constraint| {
                self.assignable_through_constraints(constraint, to, seen)
            });
            seen.pop();
            if result {
                return true;
            }
        }
        if let Type::TypeParameter(_) = to {
            return false;
        }
        // §143 rules 1b and 2a: check component typing before concrete invariance.
        if self.instance_restriction(opaque::InstanceRestriction::CompositeAssignability, from)
            || self.instance_restriction(opaque::InstanceRestriction::CompositeAssignability, to)
        {
            let fits = match (from, to) {
                (Type::Nullable(a, from_spelling), Type::Nullable(_, to_spelling))
                    if from_spelling == to_spelling =>
                {
                    self.assignable_through_constraints(a, to, seen)
                }
                (Type::Array(a), Type::Array(b))
                | (Type::Set(a), Type::Set(b))
                | (Type::Inbox(a), Type::Inbox(b))
                | (Type::Outbox(a), Type::Outbox(b))
                | (Type::Generator(a), Type::Generator(b))
                | (Type::AsyncHandle(a), Type::AsyncHandle(b))
                | (Type::IterResult(a), Type::IterResult(b)) => {
                    self.assignable_through_constraints(a, b, seen)
                }
                (Type::FixedArray(a, n), Type::FixedArray(b, m)) => {
                    n == m && self.assignable_through_constraints(a, b, seen)
                }
                (Type::Map(a, b), Type::Map(c, d)) | (Type::Worker(a, b), Type::Worker(c, d)) => {
                    self.assignable_through_constraints(a, c, seen)
                        && self.assignable_through_constraints(b, d, seen)
                }
                (Type::Func(a), Type::Func(b)) => {
                    a.callback_typedef == b.callback_typedef
                        && a.params.len() == b.params.len()
                        && a.params
                            .iter()
                            .zip(&b.params)
                            .all(|(a, b)| self.assignable_through_constraints(b, a, seen))
                        && self.assignable_through_constraints(&a.ret, &b.ret, seen)
                }
                (Type::Class(a), Type::Class(b)) => {
                    match (
                        self.instance_arguments.get(a),
                        self.instance_arguments.get(b),
                    ) {
                        (Some((a_key, a_args)), Some((b_key, b_args))) => {
                            a_key == b_key
                                && a_args.len() == b_args.len()
                                && a_args
                                    .iter()
                                    .zip(b_args)
                                    .all(|(a, b)| self.assignable_through_constraints(a, b, seen))
                        }
                        _ => false,
                    }
                }
                _ => false,
            };
            if fits {
                return true;
            }
        }
        // §235 rules 2 and 3: a concrete function type, or a nullable
        // pair of them, takes a nullable handle variance. A type parameter
        // keeps the §143 composite rules above.
        if self.function_shaped(from)
            && self.function_shaped(to)
            && !self.involves_type_parameter(from)
            && !self.involves_type_parameter(to)
            && self.type_fits(from, to)
        {
            return true;
        }
        match (from, to) {
            // §195.1 rule 2: `null` converts to the `null` spelling only.
            (Type::Null, Type::Nullable(_, spelling)) => *spelling == crate::types::Absence::Null,
            (f, Type::Nullable(inner, _)) => {
                self.assignable_through_constraints(f, inner, seen)
                    || (self.is_reference_class(f) && **inner == Type::Object)
            }
            (f, Type::Object) => self.is_reference_class(f),
            _ => false,
        }
    }

    /// Whether `ty` is a handle type: a reference class, `string`, an
    /// array, `Map`, `Set`, or a function type (compiler.md §235 rule 1).
    /// A value of `T` and a value of `T | null` have the same
    /// representation for these.
    pub(crate) fn is_handle_type(&self, ty: &Type) -> bool {
        self.is_reference_class(ty)
            || matches!(
                self.apparent_type(ty),
                Type::Str | Type::Array(_) | Type::Func(_)
            )
    }

    /// Whether `s` fits `t` (compiler.md §235 rule 2): the same type, `t`
    /// is `s | null` for a handle type `s`, two function types that rule 3
    /// relates, or `s0 | null` and `t0 | null` where `s0` fits `t0`.
    pub(crate) fn type_fits(&self, s: &Type, t: &Type) -> bool {
        if self.apparent_type(s) == self.apparent_type(t) {
            return true;
        }
        match (self.apparent_type(s), self.apparent_type(t)) {
            (
                Type::Nullable(s0, crate::types::Absence::Null),
                Type::Nullable(t0, crate::types::Absence::Null),
            ) => self.type_fits(&s0, &t0),
            (_, Type::Nullable(inner, crate::types::Absence::Null)) => {
                self.apparent_type(&inner) == self.apparent_type(s) && self.is_handle_type(s)
            }
            (Type::Func(f), Type::Func(g)) => self.function_fits(&f, &g),
            _ => false,
        }
    }

    /// The function type of `ty` through `| null`, if `ty` is a function
    /// type or a nullable function type.
    pub(crate) fn function_of(&self, ty: &Type) -> Option<crate::types::FuncType> {
        match self.apparent_type(ty) {
            Type::Func(function) => Some(*function),
            Type::Nullable(inner, _) => match self.apparent_type(&inner) {
                Type::Func(function) => Some(*function),
                _ => None,
            },
            _ => None,
        }
    }

    fn function_shaped(&self, ty: &Type) -> bool {
        self.function_of(ty).is_some()
    }

    /// Whether the function type `f` is assignable to the function type
    /// `g` (compiler.md §235 rule 3): the same parameter count, the result
    /// of `f` fits the result of `g`, and each parameter of `g` fits the
    /// parameter of `f`. No conversion runs (rule 5).
    pub(crate) fn function_fits(
        &self,
        f: &crate::types::FuncType,
        g: &crate::types::FuncType,
    ) -> bool {
        f.callback_typedef == g.callback_typedef
            && f.params.len() == g.params.len()
            && self.type_fits(&f.ret, &g.ret)
            && g.params
                .iter()
                .zip(&f.params)
                .all(|(g_param, f_param)| self.type_fits(g_param, f_param))
    }

    /// Whether a value of `from` needs a conversion at a place of `to`:
    /// rule 3 relates two function types that are not identical
    /// (compiler.md §235 rule 5a).
    pub(crate) fn needs_function_conversion(&self, from: &Type, to: &Type) -> bool {
        if self.involves_type_parameter(from) || self.involves_type_parameter(to) {
            return false;
        }
        let (Some(f), Some(g)) = (self.function_of(from), self.function_of(to)) else {
            return false;
        };
        // Two types that fit each other way are the same type, maybe under
        // another spelling, so the place needs no conversion.
        f != g && !self.function_fits(&g, &f) && self.assignable(from, to)
    }

    /// Converts a function value to the type `to` of its place when the
    /// value is assignable to `to` and rule 3 relates two function types
    /// that are not identical (compiler.md §235 rules 5a and 5b). The
    /// conversion is a `Cast` whose type is exactly `to`: each later stage
    /// reads that type, and no operation runs (rule 5). A value that is not
    /// assignable gets no conversion and keeps its diagnostic.
    pub(crate) fn place_function_value(
        &mut self,
        value: &mut hir::Expr,
        to: &Type,
        fx: &FnCtx<'p>,
    ) {
        self.discard_function_result(value, to, fx);
        if !self.needs_function_conversion(&value.ty, to) {
            return;
        }
        let inner = std::mem::replace(value, self.err_expr(value.pos.clone()));
        *value = cast_value(inner, to.clone());
    }

    /// The context of the branch `branch` of a conditional (compiler.md
    /// §242 rule 1a). With the place `leaves` of a built-in callback, a
    /// nested conditional takes that place for its own leaves, a lambda
    /// literal takes the place with its own number of parameters, and each
    /// other leaf has no context. With no such place, the branch takes
    /// `ctx`.
    pub(crate) fn leaf_context(
        &mut self,
        branch: &ast::Expression,
        leaves: Option<&CallbackLeaves>,
        ctx: Option<&Type>,
    ) -> Option<Type> {
        let Some(leaves) = leaves else {
            return ctx.cloned();
        };
        match super::expr::unparen_expr(branch) {
            ast::Expression::ConditionalExpression(_) => {
                self.callback_leaf_place = Some(CallbackLeaves {
                    nested: true,
                    ..leaves.clone()
                });
                None
            }
            ast::Expression::ArrowFunctionExpression(arrow) => leaves.ret.as_ref().map(|ret| {
                leaves.place(
                    arrow.params.items.len() + usize::from(arrow.params.rest.is_some()),
                    ret.clone(),
                )
            }),
            _ => None,
        }
    }

    /// Gives each leaf of the conditional with the branches `then` and
    /// `els` the place of the largest arity of the leaves that the place
    /// allows (compiler.md §242 rule 1a, §244 rule 2). A leaf with fewer
    /// parameters takes that place as in §244 rule 1. A nested conditional
    /// takes the type of the place when its two branches have it, and
    /// gives the diagnostic of no common type when they do not.
    pub(crate) fn place_callback_leaves(
        &mut self,
        then: &mut hir::Expr,
        els: &mut hir::Expr,
        leaves: &CallbackLeaves,
        fx: &FnCtx<'p>,
    ) {
        let mut arities = Vec::new();
        for branch in [&*then, &*els] {
            self.leaf_arities(branch, &mut arities);
        }
        let Some(&largest) = arities.iter().max() else {
            return;
        };
        // A leaf with more parameters than the place allows keeps its
        // type, so its conditional has no common type.
        let accepted = leaves.params.len() + usize::from(leaves.allow_index);
        // §320 rule 4a: a conditional cannot omit an excluded library argument.
        let omit_defaults = leaves.runtime_arity <= accepted;
        let ret = match &leaves.ret {
            Some(ret) => ret.clone(),
            None => {
                let mut results = Vec::new();
                self.callback_leaf_results(then, &mut results);
                self.callback_leaf_results(els, &mut results);
                let Some(ret) = results
                    .iter()
                    .find(|candidate| {
                        let place = crate::types::FuncType {
                            callback_typedef: None,
                            params: Vec::new(),
                            ret: (*candidate).clone(),
                        };
                        results
                            .iter()
                            .all(|actual| self.result_fits(actual, &place))
                    })
                    // If no result fits, placement must diagnose each incompatible leaf.
                    .or_else(|| results.first())
                else {
                    return;
                };
                ret.clone()
            }
        };
        let place = leaves.place(largest.clamp(leaves.params.len(), accepted), ret);
        let subject = format!("`{}` callback", leaves.method);
        self.place_leaves_with_defaults(then, &place, &subject, fx, omit_defaults);
        self.place_leaves_with_defaults(els, &place, &subject, fx, omit_defaults);
    }

    fn leaf_arities(&self, expr: &hir::Expr, out: &mut Vec<usize>) {
        if let hir::ExprKind::Cond { then, els, .. } = &expr.kind {
            self.leaf_arities(then, out);
            self.leaf_arities(els, out);
        } else if let Some(function) = self.function_of(&expr.ty) {
            out.push(function.params.len());
        }
    }

    fn callback_leaf_results(&self, expr: &hir::Expr, out: &mut Vec<Type>) {
        if let hir::ExprKind::Cond { then, els, .. } = &expr.kind {
            self.callback_leaf_results(then, out);
            self.callback_leaf_results(els, out);
        } else if let Some(function) = self.function_of(&expr.ty) {
            out.push(function.ret);
        }
    }

    /// The type of a list of function values with no context (compiler.md
    /// §248 rules 1 to 3): the type of the first value that each other
    /// value fits by the value-taking check of §240 rule 2a. Each other
    /// value then takes that type as its place, as a leaf of §242 rule 1a
    /// does, with its adapter. Returns `None` and changes nothing when a
    /// value is not of a function type, a value involves a type
    /// parameter, or no value has such a type.
    pub(crate) fn place_function_list(
        &mut self,
        values: &mut [&mut hir::Expr],
        fx: &FnCtx<'p>,
    ) -> Option<Type> {
        if values.iter().any(|value| {
            !matches!(self.apparent_type(&value.ty), Type::Func(_))
                || self.involves_type_parameter(&value.ty)
        }) {
            return None;
        }
        let mut selected = None;
        for candidate in 0..values.len() {
            let ty = values[candidate].ty.clone();
            let mut each_fits = true;
            for (index, value) in values.iter().enumerate() {
                if index != candidate && !self.leaves_fit(value, &ty, fx) {
                    each_fits = false;
                    break;
                }
            }
            if each_fits {
                selected = Some((candidate, ty));
                break;
            }
        }
        let (selected, ty) = selected?;
        for (index, value) in values.iter_mut().enumerate() {
            if index != selected {
                self.place_leaves(value, &ty, "function value", fx);
            }
        }
        Some(ty)
    }

    /// Whether each leaf of `value` fits `to` by the value-taking check of
    /// compiler.md §240 rule 2a. The check runs on a copy, so `value` and
    /// the lambda numbering stay unchanged.
    fn leaves_fit(&mut self, value: &hir::Expr, to: &Type, fx: &FnCtx<'p>) -> bool {
        if let hir::ExprKind::Cond { then, els, .. } = &value.kind {
            return self.leaves_fit(then, to, fx) && self.leaves_fit(els, to, fx);
        }
        let next_lambda_id = self.next_lambda_id;
        let next_lambda_ordinal = self.next_lambda_ordinal;
        let fits = self.place_value(&mut value.clone(), to, fx);
        self.next_lambda_id = next_lambda_id;
        self.next_lambda_ordinal = next_lambda_ordinal;
        fits
    }

    /// Places each leaf of `expr` at `place` using the user-place check
    /// (compiler.md §313 rule 1). A dropped handle names `subject`, as
    /// the callback itself does (§247 rule 1).
    fn place_leaves(&mut self, expr: &mut hir::Expr, place: &Type, subject: &str, fx: &FnCtx<'p>) {
        self.place_leaves_with_defaults(expr, place, subject, fx, true);
    }

    fn place_leaves_with_defaults(
        &mut self,
        expr: &mut hir::Expr,
        place: &Type,
        subject: &str,
        fx: &FnCtx<'p>,
        omit_defaults: bool,
    ) {
        if let hir::ExprKind::Cond { then, els, .. } = &mut expr.kind {
            self.place_leaves_with_defaults(then, place, subject, fx, omit_defaults);
            self.place_leaves_with_defaults(els, place, subject, fx, omit_defaults);
            if self.apparent_type(&then.ty) == Type::Error
                || self.apparent_type(&els.ty) == Type::Error
            {
                expr.ty = Type::Error;
            } else if self.apparent_type(&then.ty) == self.apparent_type(&els.ty) {
                expr.ty = then.ty.clone();
            } else {
                let message = format!(
                    "conditional branches have no common type: `{}` and `{}`",
                    self.type_name(&then.ty),
                    self.type_name(&els.ty),
                );
                self.reject_subset(
                    RejectionSite::ConditionalJoinGeneralUnionAndUndefined,
                    message,
                    expr.pos.clone(),
                );
                expr.ty = Type::Error;
            }
            return;
        }
        // compiler.md §244 rule 4 and §320 rule 1: excess parameters keep
        // the branch diagnostic unless trailing defaults can be omitted.
        if self
            .function_of(&expr.ty)
            .zip(self.function_of(place))
            .is_some_and(|(own, target)| {
                own.params.len() > target.params.len()
                    && (!omit_defaults
                        || self
                            .function_value_required(expr, fx)
                            .is_none_or(|required| required > target.params.len()))
            })
        {
            return;
        }
        let before = self.diags.len();
        self.require_expr_assignable_subject(expr, place, fx, "the callback", subject);
        if self.diags.len() != before {
            expr.ty = Type::Error;
        }
    }

    /// Whether a call of a place with the result `void` can discard the
    /// result `ret` (compiler.md §240 rule 1, §242 rules 2 and 5): a value
    /// that is not `void` and holds no handle at any depth, by the
    /// predicate of the drop check (§188.1 rule 1). A discarded handle has
    /// no holder that awaits it.
    fn result_can_be_discarded(&self, ret: &Type) -> bool {
        let ret = self.apparent_type(ret);
        !matches!(ret, Type::Void | Type::Error) && !ret.holds_async_handle()
    }

    /// A lambda literal with a value result, in a place of a function type
    /// with the result `void` (compiler.md §242 rules 2 and 3). If the
    /// lambda is not async, its result is not `void` and carries no handle,
    /// and the lambda with the result `void` fits the place, the lambda gets
    /// the result `void`: each `return e;` of its body becomes `e; return;`.
    /// The body was checked against the annotation before. Returns whether
    /// the lambda changed.
    fn discard_lambda_result(&mut self, value: &mut hir::Expr, to: &Type) -> bool {
        let hir::ExprKind::Lambda {
            is_async: false,
            ret,
            body,
            ..
        } = &mut value.kind
        else {
            return false;
        };
        let Some(place) = self.function_of(to) else {
            return false;
        };
        if self.apparent_type(&place.ret) != Type::Void || !self.result_can_be_discarded(ret) {
            return false;
        }
        let Some(own) = self.function_of(&value.ty) else {
            return false;
        };
        let discarding = crate::types::FuncType {
            callback_typedef: None,
            params: own.params.clone(),
            ret: Type::Void,
        };
        if !self.function_fits(&discarding, &place) {
            return false;
        }
        *ret = Type::Void;
        discard_return_values(body);
        value.ty = Type::func(own.params, Type::Void);
        true
    }

    /// Converts a function value to its place (compiler.md §240 rule 2,
    /// §242 rule 2, §243 rules 1 and 2). A lambda literal with fewer
    /// parameters takes the trailing parameters of the place, then a lambda
    /// literal with a value result takes a `void` result. A reference to a
    /// function declaration or a static method becomes a lambda with no
    /// environment that calls it, when the place has more parameters or a
    /// `void` result that discards the value. Another value is unchanged.
    pub(crate) fn discard_function_result(
        &mut self,
        value: &mut hir::Expr,
        to: &Type,
        fx: &FnCtx<'p>,
    ) {
        self.pad_lambda_parameters(value, to);
        if self.discard_lambda_result(value, to) {
            return;
        }
        self.adapt_function_reference(value, to, fx);
    }

    /// Whether the first parameters of the place `place` fit the parameters
    /// `params`, and a value of the result `ret` fits the result of the
    /// place, or the place discards it (compiler.md §243 rules 1 and 2).
    fn prefix_fits(&self, params: &[Type], ret: &Type, place: &crate::types::FuncType) -> bool {
        self.prefix_parameters_fit(params, place) && self.result_fits(ret, place)
    }

    /// Whether the first parameters of the place `place` fit the parameters
    /// `params` (compiler.md §243 rules 1 and 2).
    fn prefix_parameters_fit(&self, params: &[Type], place: &crate::types::FuncType) -> bool {
        params.len() <= place.params.len()
            && place
                .params
                .iter()
                .zip(params)
                .all(|(place_param, param)| self.type_fits(place_param, param))
    }

    /// Whether a value of the result `ret` fits the result of the place
    /// `place`, or the place discards it (compiler.md §240 rule 1, §242
    /// rule 5).
    fn result_fits(&self, ret: &Type, place: &crate::types::FuncType) -> bool {
        self.type_fits(ret, &place.ret)
            || (self.apparent_type(&place.ret) == Type::Void && self.result_can_be_discarded(ret))
    }

    /// A lambda literal with `N` parameters, in a place of a function type
    /// with `M > N` parameters, takes the `M - N` trailing parameters of
    /// the place (compiler.md §243 rule 1). The added parameters have no
    /// name in the source, and the body does not read them.
    fn pad_lambda_parameters(&mut self, value: &mut hir::Expr, to: &Type) {
        let (Some(place), Some(own)) = (self.function_of(to), self.function_of(&value.ty)) else {
            return;
        };
        let hir::ExprKind::Lambda { id, params, .. } = &mut value.kind else {
            return;
        };
        if own.params.len() >= place.params.len()
            || !self.prefix_fits(&own.params, &own.ret, &place)
        {
            return;
        }
        let pos = value.pos.clone();
        let mut padded = own.params.clone();
        for (index, ty) in place.params.iter().enumerate().skip(own.params.len()) {
            params.push(synthetic_param(
                format!("[[pad#{}.{index}]]", id.0),
                ty,
                &pos,
            ));
            padded.push(ty.clone());
        }
        // The lambda keeps its own parameter types; a place of other types
        // that fit adds the cast of §235 rule 5a after this.
        value.ty = Type::func(padded, own.ret);
    }

    /// The callee of an adapter (compiler.md §240 rule 2, §243 rule 2,
    /// §246 rules 1 and 2): a function declaration or a static method, a
    /// const local of a function type, or a module-level `const` of a
    /// function type. A const local is captured by value, as a lambda
    /// written in the source captures it. Another value has no adapter.
    fn adapter_callee(&self, value: &hir::Expr, fx: &FnCtx<'p>) -> Option<AdapterCallee> {
        let value_callee = |function: crate::types::FuncType,
                            captures: Vec<hir::Capture>,
                            required: Option<usize>| AdapterCallee {
            callee: hir::Callee::Value(Box::new(value.clone())),
            refused: false,
            is_async: matches!(self.apparent_type(&function.ret), Type::AsyncHandle(_)),
            own: function.params,
            ret: function.ret,
            captures,
            required,
        };
        match &value.kind {
            hir::ExprKind::FuncRef(symbol) => {
                let sig = self.fn_sigs.get(symbol.full_text())?;
                Some(AdapterCallee {
                    callee: hir::Callee::Func(symbol.clone()),
                    own: sig.params.iter().map(|p| p.ty().clone()).collect(),
                    ret: sig.ret.clone(),
                    captures: Vec::new(),
                    refused: sig.generic || sig.is_generator,
                    is_async: sig.is_async,
                    required: sig.params.iter().any(|p| p.has_default).then(|| {
                        sig.params
                            .iter()
                            .rposition(|p| !p.has_default)
                            .map_or(0, |i| i + 1)
                    }),
                })
            }
            hir::ExprKind::Local(name, ..) => {
                let local = fx
                    .scopes
                    .iter()
                    .rev()
                    .find_map(|scope| scope.vars.get(name).cloned())?;
                if local.mutable || local.caught {
                    return None;
                }
                let Type::Func(function) = self.apparent_type(&value.ty) else {
                    return None;
                };
                // The capture of a written lambda (compiler.md §246 rule 3).
                Some(value_callee(
                    *function,
                    vec![super::lookup::local_capture(name, &local)],
                    local.function_value_required,
                ))
            }
            hir::ExprKind::Global(symbol, _) => {
                let sig = self.global_sigs.get(symbol.full_text())?;
                if sig.mutable {
                    return None;
                }
                let required = sig.function_value_required;
                let Type::Func(function) = self.apparent_type(&value.ty) else {
                    return None;
                };
                Some(value_callee(*function, Vec::new(), required))
            }
            _ => None,
        }
    }

    /// Whether `value` is a function value that is not a name of
    /// compiler.md §246 rules 1 and 2, and that rule 1 would take if it were
    /// a const local name (§246 rule 5). The decision is the one of rule 1:
    /// the same callee facts, the same fit of the adapter, and the
    /// value-taking check of the adapted type against the place.
    pub(crate) fn needs_adapter_name(
        &mut self,
        value: &hir::Expr,
        to: &Type,
        fx: &FnCtx<'p>,
    ) -> bool {
        if matches!(
            value.kind,
            hir::ExprKind::FuncRef(_) | hir::ExprKind::Lambda { .. } | hir::ExprKind::Cond { .. }
        ) {
            return false;
        }
        let omits = self
            .function_of(&value.ty)
            .zip(self.function_of(to))
            .is_some_and(|(own, place)| own.params.len() > place.params.len());
        if self.adapter_callee(value, fx).is_some()
            && (!omits || self.adapter_default_callee(value, fx).is_some())
        {
            return false;
        }
        let Some(target) = self.callee_facts(value, fx) else {
            return false;
        };
        self.function_of(to)
            .and_then(|place| self.adapter_shape(&target, &place, false))
            .is_some_and(|shape| self.assignable(&shape.ty, to))
    }

    /// The facts of `value` as the callee of an adapter: those of
    /// [`Self::adapter_callee`], or, for another value of a function type,
    /// those of a const local name with its type (compiler.md §246 rule 5,
    /// §247 rule 1).
    fn callee_facts(&self, value: &hir::Expr, fx: &FnCtx<'p>) -> Option<AdapterCallee> {
        if let Some(callee) = self.adapter_callee(value, fx) {
            return Some(callee);
        }
        let Type::Func(function) = self.apparent_type(&value.ty) else {
            return None;
        };
        Some(AdapterCallee {
            callee: hir::Callee::Value(Box::new(value.clone())),
            refused: false,
            is_async: matches!(self.apparent_type(&function.ret), Type::AsyncHandle(_)),
            own: function.params,
            ret: function.ret,
            captures: Vec::new(),
            required: self.function_value_required(value, fx),
        })
    }

    /// The result of `value` when the place `to` drops it and the result
    /// holds an async handle (compiler.md §247 rule 1): the place is a
    /// function type with the result `void`, and the value fits it with the
    /// adapter of §240 rule 2, §243, or §246, except for its result. The
    /// decision is the one of the adapter: [`Self::adapter_shape`] with the
    /// result that the place drops, and the adapted type fits the place. A
    /// result that contains the error type has its diagnostic already. A
    /// conditional is not a value here; each of its leaves is (§247 rule
    /// 3).
    pub(crate) fn dropped_handle(
        &self,
        value: &hir::Expr,
        to: &Type,
        fx: &FnCtx<'p>,
    ) -> Option<Type> {
        if matches!(value.kind, hir::ExprKind::Cond { .. }) {
            return None;
        }
        let place = self.function_of(to)?;
        if self.apparent_type(&place.ret) != Type::Void {
            return None;
        }
        // The result of the value is the one of its type: the signature of
        // an async function records the awaited result.
        let Type::Func(function) = self.apparent_type(&value.ty) else {
            return None;
        };
        let ret = self.apparent_type(&function.ret);
        if !ret.holds_async_handle() || super::interface::poisoned(&ret) {
            return None;
        }
        let target = AdapterCallee {
            ret: function.ret.clone(),
            ..self.callee_facts(value, fx)?
        };
        self.adapter_shape(&target, &place, true)
            .filter(|shape| self.assignable(&shape.ty, to))
            .map(|_| function.ret)
    }

    /// The text of the diagnostic of compiler.md §247 rule 2 for `value`
    /// with the result `handle` in the place `to`, after `subject`, such as
    /// "callback".
    pub(crate) fn dropped_handle_message(
        &self,
        value: &hir::Expr,
        handle: &Type,
        to: &Type,
        subject: &str,
    ) -> String {
        let name = match &value.kind {
            hir::ExprKind::FuncRef(symbol) => Some(hir::source_name(symbol.full_text())),
            hir::ExprKind::Local(name, ..) => Some(name.clone()),
            hir::ExprKind::Global(symbol, _) => Some(symbol.source_name()),
            _ => None,
        };
        let subject = match name {
            Some(name) => format!("{subject} `{name}`"),
            None => subject.to_string(),
        };
        let handle = self.type_name(handle);
        format!(
            "{subject} returns `{handle}`, which the place `{}` drops, and no holder awaits the handle; a place with the result `{handle}` can await it",
            self.type_name(to)
        )
    }

    /// The shape of the adapter of `target` in the place `place`, when the
    /// place needs one and `target` takes it (compiler.md §240 rule 2,
    /// §243 rule 2, §246 rule 1, §320 rule 1): the place omits trailing
    /// defaults, has more parameters, or has the
    /// result `void` and the value a value result to discard. The value is
    /// not refused, has no default parameter when the place has more
    /// parameters, and its parameters and result fit the place. With
    /// `drops_handle`, the result of the value holds an async handle that
    /// the `void` place drops (compiler.md §247 rule 1): the shape is the
    /// one that the adapter has if the handle were a value to discard, so
    /// an async value is not refused and the result fits.
    fn adapter_shape(
        &self,
        target: &AdapterCallee,
        place: &crate::types::FuncType,
        drops_handle: bool,
    ) -> Option<AdapterShape> {
        let fewer = target.own.len() < place.params.len();
        let omits = target.own.len() > place.params.len()
            && target
                .required
                .is_some_and(|required| place.params.len() >= required);
        if target.own.len() > place.params.len() && !omits {
            return None;
        }
        let place_void = self.apparent_type(&place.ret) == Type::Void;
        let discards = place_void && self.apparent_type(&target.ret) != Type::Void;
        let result_fits = if drops_handle {
            place_void
        } else {
            self.result_fits(&target.ret, place)
        };
        if target.refused
            || (target.is_async && !drops_handle)
            || (fewer && target.required.is_some())
            || (!fewer && !omits && !discards)
            || !self.prefix_parameters_fit(
                &target.own[..target.own.len().min(place.params.len())],
                place,
            )
            || !result_fits
        {
            return None;
        }
        let ret = if discards {
            Type::Void
        } else {
            target.ret.clone()
        };
        let mut params = target.own[..target.own.len().min(place.params.len())].to_vec();
        params.extend(place.params.iter().skip(target.own.len()).cloned());
        Some(AdapterShape {
            ty: Type::func(params.clone(), ret.clone()),
            params,
            ret,
            discards,
        })
    }

    /// The text of the diagnostic of compiler.md §246 rule 5 for `value`,
    /// after `subject`, such as "callback".
    pub(crate) fn adapter_name_message(
        &self,
        value: &hir::Expr,
        place: &Type,
        subject: &str,
    ) -> String {
        let name = match &value.kind {
            hir::ExprKind::Local(name, ..) => Some(name.clone()),
            hir::ExprKind::Global(symbol, _) => Some(symbol.source_name()),
            _ => None,
        };
        let subject = match name {
            Some(name) => format!("{subject} `{name}`"),
            None => subject.to_string(),
        };
        if self
            .function_of(&value.ty)
            .zip(self.function_of(place))
            .is_some_and(|(own, place)| own.params.len() > place.params.len())
        {
            return format!(
                "{subject} needs an adapter for this place, but its defaults are not known at check time; write a lambda that calls the function"
            );
        }
        format!(
            "{subject} needs an adapter for this place, and only a const local or a module `const` takes one; copy it into a const local, or write a lambda that calls it"
        )
    }

    /// A function value in a place of a function type (compiler.md §240
    /// rules 1 and 2, §243 rule 2, §246 rules 1 and 2). A reference to a
    /// function declaration, a static method, a const local, or a module
    /// `const` becomes a lambda with the parameters of the place, which
    /// calls the value with those arguments when trailing defaults are
    /// omitted (§320 rule 2), or its own number of arguments when the place
    /// has more parameters, or when the place has the result `void` and the
    /// value a value result to discard. A const local is captured by value.
    /// The value is not generic, not async, and not a generator. With more
    /// parameters in the place, it has no default parameter. Another value
    /// is unchanged.
    fn adapt_function_reference(&mut self, value: &mut hir::Expr, to: &Type, fx: &FnCtx<'p>) {
        let Some(place) = self.function_of(to) else {
            return;
        };
        let Some(target) = self.adapter_callee(value, fx) else {
            return;
        };
        let Some(AdapterShape {
            params,
            ret,
            discards,
            ..
        }) = self
            .adapter_shape(&target, &place, false)
            .filter(|shape| self.assignable(&shape.ty, to))
        else {
            return;
        };
        let callee = if params.len() < target.own.len() {
            let Some(callee) = self.adapter_default_callee(value, fx) else {
                return;
            };
            callee
        } else {
            target.callee
        };
        let own = target.own;
        let call_ret = target.ret;
        let pos = value.pos.clone();
        let names: Vec<String> = (0..params.len())
            .map(|index| format!("[[discard#{}.{index}]]", self.next_lambda_ordinal))
            .collect();
        let call = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: hir::ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee,
                args: names
                    .iter()
                    .zip(&own)
                    .map(|(name, ty)| hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: hir::ExprKind::Local(name.clone(), ty.clone(), false),
                        ty: ty.clone(),
                        pos: pos.clone(),
                    })
                    .collect(),
            },
            ty: call_ret,
            pos: pos.clone(),
        };
        let body = if discards || self.apparent_type(&ret) == Type::Void {
            vec![hir::Stmt::Expr(call)]
        } else {
            vec![hir::Stmt::Return {
                value: Some(call),
                pos: pos.clone(),
            }]
        };
        let id = hir::LambdaId(self.next_lambda_id);
        self.next_lambda_id += 1;
        self.next_lambda_ordinal += 1;
        *value = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: hir::ExprKind::Lambda {
                called: false,
                group: None,
                id,
                params: names
                    .iter()
                    .zip(&params)
                    .map(|(name, ty)| synthetic_param(name.clone(), ty, &pos))
                    .collect(),
                is_async: false,
                owns_environment: false,
                ret: ret.clone(),
                body,
                captures: target.captures,
                can_raise: false,
            },
            ty: Type::func(params, ret),
            pos,
        };
    }

    /// Detects callback identity in a cast type (compiler.md §274 rule 7).
    pub(crate) fn contains_callback_identity(&self, ty: &Type) -> bool {
        let ty = self.apparent_type(ty);
        if let Type::Func(function) = &ty {
            if function.callback_typedef.is_some() {
                return true;
            }
        }
        if let Type::Class(id) = &ty {
            if let Some((_, args)) = self.instance_arguments.get(id) {
                return args.iter().any(|arg| self.contains_callback_identity(arg));
            }
        }
        ty.contained_types()
            .iter()
            .any(|inner| self.contains_callback_identity(inner))
    }

    /// The check of a value against a place, with no diagnostic (compiler.md
    /// §240 rule 2a): the value takes the conversion of its place
    /// ([`Self::place_function_value`]), then its type is checked. Returns
    /// whether the value fits the place. A value that does not fit is
    /// unchanged.
    pub(crate) fn place_value(&mut self, value: &mut hir::Expr, to: &Type, fx: &FnCtx<'p>) -> bool {
        if let Some(own) = self.function_of(&value.ty) {
            if own.callback_typedef.is_some()
                && self
                    .function_of(to)
                    .is_some_and(|target| target.callback_typedef != own.callback_typedef)
            {
                return false;
            }
        }
        // compiler.md §274 rule 7: only clean literals and named functions convert.
        if let Some(mut target) = self.function_of(to) {
            if target.callback_typedef.is_some() {
                let clean = match &value.kind {
                    hir::ExprKind::Lambda { captures, .. } => captures.is_empty(),
                    hir::ExprKind::FuncRef(_) => true,
                    _ => false,
                };
                let named_key = match &value.kind {
                    hir::ExprKind::FuncRef(symbol) => {
                        Some(format!("c-callback-adapter:{symbol:?}:{target:?}"))
                    }
                    _ => None,
                };
                if let Some(symbol) = named_key
                    .as_ref()
                    .and_then(|key| self.instance_symbols.get(key))
                {
                    value.kind =
                        hir::ExprKind::FuncRef(hir::Symbol::from_full_text(symbol.clone()));
                    value.ty = Type::Func(Box::new(target));
                    return self.assignable(&value.ty, to);
                }
                let identity = target.callback_typedef.take();
                if clean
                    && self
                        .function_of(&value.ty)
                        .is_some_and(|own| own.params.len() <= target.params.len())
                {
                    // compiler.md §328 rule 1: apply the ordinary parameter
                    // and result rules before the C callback identity.
                    let plain = Type::Func(Box::new(target.clone()));
                    self.place_function_value(value, &plain, fx);
                    if self.assignable(&value.ty, &plain) {
                        if let Some(key) = named_key {
                            self.share_c_callback_adapter(value, key);
                        }
                        target.callback_typedef = identity;
                        value.ty = Type::Func(Box::new(target));
                    }
                }
            }
        }
        self.convert_string_operand(value, super::string_operand::StringOperand::Place(to));
        self.place_function_value(value, to, fx);
        // §436: only a null-spelled alias place accepts the null literal.
        if matches!(value.kind, hir::ExprKind::Null)
            && matches!(
                self.apparent_type(to),
                Type::Nullable(_, crate::types::Absence::Null)
            )
            && self.nullable_alias_context(to).is_some()
        {
            value.ty = self.apparent_type(to);
        }
        let accepted = self.assignable(&value.ty, to);
        // §431 rule 3: retain the reader for the representation pass.
        if accepted
            && self.apparent_type(&value.ty) == Type::Null
            && !matches!(value.kind, hir::ExprKind::Null)
            && (self.nullable_alias_context(to).is_some()
                || hir::nullable_alias::null_needs_reader(value, to))
        {
            *value = hir::Expr {
                kind: hir::ExprKind::Cast(Box::new(value.clone())),
                ty: self.apparent_type(to),
                ..value.clone()
            };
        }
        accepted
    }

    /// Gives each named C callback adapter one program-wide function
    /// (compiler.md §328 rule 2). Ordinary full-arity references keep their code.
    fn share_c_callback_adapter(&mut self, value: &mut hir::Expr, key: String) {
        if let hir::ExprKind::Cast(inner) = &mut value.kind {
            self.share_c_callback_adapter(inner, key);
            return;
        }
        let hir::ExprKind::Lambda {
            params, ret, body, ..
        } = &value.kind
        else {
            return;
        };
        let name = "[[C callback adapter]]".to_owned();
        let symbol = super::identity::instance_symbol(&key, &name);
        let mut helper = hir::Function::new_synthesized_helper(
            name,
            params.clone(),
            ret.clone(),
            body.clone(),
            value.pos.clone(),
        );
        helper.symbol = hir::Symbol::from_full_text(symbol.clone());
        self.push_narrowing_helper(helper);
        self.instance_symbols.insert(key, symbol.clone());
        value.kind = hir::ExprKind::FuncRef(hir::Symbol::from_full_text(symbol));
    }

    /// Converts an accepted built-in callback to the function type of its
    /// place: the parameters that the method passes (with the trailing
    /// index when the callback takes it), and the result type `ret`, or
    /// the result of the callback when the method reads it from the
    /// callback (compiler.md §235 rule 5a).
    pub(crate) fn place_callback_value(
        &mut self,
        mut callback: hir::Expr,
        params: &[Type],
        ret: Option<&Type>,
        fx: &FnCtx<'p>,
    ) -> hir::Expr {
        let Type::Func(own) = self.apparent_type(&callback.ty) else {
            return callback;
        };
        let mut place_params = params.to_vec();
        if own.params.len() == params.len() + 1 {
            place_params.push(Type::I32);
        }
        let place = Type::func(place_params, ret.cloned().unwrap_or(own.ret));
        self.place_function_value(&mut callback, &place, fx);
        callback
    }

    pub(super) fn contains_string_alias(ty: &Type) -> bool {
        match ty {
            Type::StringAlias(_) => true,
            Type::FixedArray(element, _)
            | Type::Array(element)
            | Type::Set(element)
            | Type::Nullable(element, _)
            | Type::Generator(element)
            | Type::IterResult(element) => Self::contains_string_alias(element),
            Type::Map(key, value) => {
                Self::contains_string_alias(key) || Self::contains_string_alias(value)
            }
            Type::Func(function) => {
                function.params.iter().any(Self::contains_string_alias)
                    || Self::contains_string_alias(&function.ret)
            }
            _ => false,
        }
    }

    /// The §52 boundary spellings whose storage is exactly one wire value,
    /// or a zero-copy descriptor of wire-value elements.
    pub(super) fn supported_wire_alias_boundary_type(ty: &Type) -> bool {
        match ty {
            Type::StringAlias(_) => true,
            Type::Array(element) => matches!(&**element, Type::StringAlias(_)),
            _ => false,
        }
    }

    /// Whether `from` and `to` are nullable types of different absence
    /// spellings, and `from` converts to `to` under the spelling of `to`
    /// (compiler.md §195.1 rule 2).
    pub(crate) fn converts_across_spellings(&self, from: &Type, to: &Type) -> bool {
        match (self.apparent_type(from), self.apparent_type(to)) {
            (Type::Nullable(inner, from_spelling), Type::Nullable(_, to_spelling))
                if from_spelling != to_spelling =>
            {
                self.assignable(&Type::nullable_spelled(*inner, to_spelling), to)
            }
            _ => false,
        }
    }

    /// Emits the rule-specific diagnostic for a failed assignment of a
    /// type where no value flows. Such a check cannot record a conversion,
    /// so it accepts no function type that needs one (compiler.md §235
    /// rule 5d): a value check uses [`Self::require_expr_assignable`].
    pub(crate) fn require_assignable(&mut self, from: &Type, to: &Type, pos: Pos, what: &str) {
        if self.assignable(from, to) && !self.needs_function_conversion(from, to) {
            return;
        }
        self.report_not_assignable(from, to, pos, what);
    }

    /// Checks a return value against the result type. An async return of a
    /// handle adopts it before this check (compiler.md §236), so a handle
    /// that reaches this check is a type mismatch.
    pub(super) fn require_return_assignable(
        &mut self,
        from: &mut hir::Expr,
        to: &Type,
        fx: &FnCtx<'p>,
    ) {
        self.require_expr_assignable(from, to, fx, "the return value");
    }

    /// The fix that a rejection of a `string | null` operand (§218.1 rule
    /// 5) or an `A | null` operand of a string-literal alias (compiler.md
    /// §407 rule 6) states, or nothing for other operands.
    pub(super) fn null_test_fix(&self, operands: &[&Type]) -> String {
        let nullable_string = operands.iter().any(
            |ty| matches!(self.apparent_type(ty), Type::Nullable(inner, _) if self.apparent_type(&inner) == Type::Str),
        );
        if nullable_string
            && operands.iter().any(|ty| {
                self.apparent_type(ty).absence() == Some(crate::types::Absence::Undefined)
            })
        {
            return "; narrow with `!== undefined` first to get a `string`".to_owned();
        }
        if nullable_string {
            return "; a null test first gives a `string`".to_owned();
        }
        operands
            .iter()
            .find_map(|ty| self.nullable_alias_context(ty))
            .map(|alias| {
                let name = self.type_name(&Type::StringAlias(alias));
                format!("; a null test first gives the alias `{name}`")
            })
            .unwrap_or_default()
    }

    /// Indexed nullable aliases use the nullable string reason (§433 rule 3).
    pub(super) fn null_test_fix_for_exprs(&self, operands: &[&hir::Expr]) -> String {
        let types = operands.iter().map(|value| &value.ty).collect::<Vec<_>>();
        let fix = self.null_test_fix(&types);
        if operands
            .iter()
            .any(|value| matches!(value.kind, hir::ExprKind::Index { .. }))
        {
            fix.replace("the alias", "a")
        } else {
            fix
        }
    }

    /// Keeps the C17 classification at an assignment rejection.
    pub(super) fn require_expr_assignable(
        &mut self,
        from: &mut hir::Expr,
        to: &Type,
        fx: &FnCtx<'p>,
        what: &str,
    ) {
        self.require_expr_assignable_subject(from, to, fx, what, "function value");
    }

    // compiler.md §313 rule 1: callback leaves use the user-place check.
    fn require_expr_assignable_subject(
        &mut self,
        from: &mut hir::Expr,
        to: &Type,
        fx: &FnCtx<'p>,
        what: &str,
        subject: &str,
    ) {
        if !self.place_value(from, to, fx) {
            // compiler.md §247 rule 1: a value that fits except for the
            // handle that the place drops names the handle.
            if let Some(handle) = self.dropped_handle(from, to, fx) {
                let message = self.dropped_handle_message(from, &handle, to, subject);
                self.reject_subset(
                    RejectionSite::VoidPlaceDropsAsyncHandle,
                    message,
                    from.pos.clone(),
                );
                return;
            }
            // compiler.md §246 rule 5: a value that fits with an adapter
            // names the cause.
            if self.needs_adapter_name(from, to, fx) {
                let message = self.adapter_name_message(from, to, "function value");
                self.reject_subset(
                    if self
                        .function_of(&from.ty)
                        .zip(self.function_of(to))
                        .is_some_and(|(own, place)| own.params.len() > place.params.len())
                    {
                        RejectionSite::FunctionDefaultsAdapterNeedsConstName
                    } else if fx.parameter_value(from) {
                        RejectionSite::FunctionParameterNeedsConstName
                    } else {
                        RejectionSite::FunctionValueAdapterNeedsConstName
                    },
                    message,
                    from.pos.clone(),
                );
                return;
            }
            if matches!(self.apparent_type(&from.ty), Type::Nullable(inner, _) if *inner == self.apparent_type(to) || (matches!(self.apparent_type(&inner), Type::StringAlias(_)) && self.apparent_type(to) == Type::Str))
                && self.indexed_nullable_error(
                    from,
                    fx,
                    if matches!(self.apparent_type(to), Type::Func(_)) {
                        RejectionSite::NullableCall
                    } else {
                        RejectionSite::NullableNominalAssignment
                    },
                    from.pos.clone(),
                )
            {
                return;
            }
            if matches!(self.apparent_type(&from.ty), Type::Nullable(inner, _) if *inner == self.apparent_type(to))
                && matches!(
                    self.apparent_type(to),
                    Type::Class(_) | Type::Map(..) | Type::Set(_)
                )
                && super::expr::path_key(from).is_some_and(|key| fx.finally_ended_path(&key))
            {
                self.reject_subset(
                    RejectionSite::NullableNominalAssignmentFinallyJump,
                    format!(
                        "nominal types are not interchangeable: {} expects `{}`, got `{}`",
                        what,
                        self.type_name(to),
                        self.type_name(&from.ty)
                    ),
                    from.pos.clone(),
                );
                return;
            }
            if matches!(self.apparent_type(&from.ty), Type::Nullable(inner, _) if *inner == self.apparent_type(to))
                && super::expr::path_key(from)
                    .is_some_and(|key| fx.ended_shared_narrowing.contains(&key))
            {
                let nominal = matches!(
                    self.apparent_type(to),
                    Type::Class(_) | Type::Map(..) | Type::Set(_)
                );
                let (site, reason) = if nominal {
                    (
                        RejectionSite::NullableNominalAssignmentShared,
                        "nominal types are not interchangeable",
                    )
                } else {
                    (RejectionSite::NullableAssignmentShared, "type mismatch")
                };
                self.reject_subset(
                    site,
                    format!(
                        "{}: {} expects `{}`, got `{}`",
                        reason,
                        what,
                        self.type_name(to),
                        self.type_name(&from.ty)
                    ),
                    from.pos.clone(),
                );
                return;
            }
            if matches!(self.apparent_type(&from.ty), Type::Nullable(inner, _) if *inner == self.apparent_type(to))
                && matches!(
                    self.apparent_type(to),
                    Type::Class(_) | Type::Map(..) | Type::Set(_)
                )
                && fx.loop_ended_fact(from)
            {
                self.reject_subset(
                    RejectionSite::NullableNominalAssignmentLoopHead,
                    format!(
                        "nominal types are not interchangeable: {} expects `{}`, got `{}`",
                        what,
                        self.type_name(to),
                        self.type_name(&from.ty)
                    ),
                    from.pos.clone(),
                );
                return;
            }
            if self
                .function_of(to)
                .is_some_and(|target| target.callback_typedef.is_some())
            {
                let cause = self.c_callback_rejection_cause(from, to);
                let clean = match &from.kind {
                    hir::ExprKind::FuncRef(_) => true,
                    hir::ExprKind::Lambda { captures, .. } => captures.is_empty(),
                    _ => false,
                };
                let site = if clean && !self.ts_erased_assignable(&from.ty, to) {
                    RejectionSite::AssignmentTypeMismatch
                } else {
                    RejectionSite::CCallbackRequiresNoEnvironment
                };
                self.reject_subset(
                    site,
                    format!(
                        "{cause} cannot take the C callback type `{}`",
                        self.type_name(to)
                    ),
                    from.pos.clone(),
                );
                return;
            }
            // §437.2: a function result needs an explicit value conversion.
            if self
                .function_of(&from.ty)
                .zip(self.function_of(to))
                .is_some_and(|(own, target)| {
                    own.params == target.params
                        && matches!(self.apparent_type(&own.ret), Type::StringAlias(_))
                        && self.apparent_type(&target.ret) == Type::Str
                })
            {
                let mut diagnostic = super::rejection::diagnostic(
                    RejectionSite::ErasedAssignableTypeMismatch,
                    format!(
                        "type mismatch: {what} expects `{}`, got `{}`",
                        self.type_name(to),
                        self.type_name(&from.ty)
                    ),
                    from.pos.clone(),
                );
                diagnostic.example = Some(&crate::divergence::DivergenceEntry {
                        ts: "type A = \"x\" | \"y\"; function f(): A { return \"x\"; } const g: () => string = f;",
                        subscript: "type A = \"x\" | \"y\"; function f(): A { return \"x\"; } const g = (): string => f();",
                        why: "Alias results carry discriminants. String results carry references. An explicit wrapper converts each result.",
                        collision: "compiler.md §437.2",
                    });
                self.diags.push(diagnostic);
                return;
            }
            self.report_not_assignable(&from.ty, to, from.pos.clone(), what);
        }
    }

    /// Names the incompatible part of a C callback conversion
    /// (compiler.md §328 rule 3, §274 rule 7).
    fn c_callback_rejection_cause(&self, from: &hir::Expr, to: &Type) -> String {
        let signature = match &from.kind {
            hir::ExprKind::FuncRef(symbol) => self.fn_sigs.get(symbol.full_text()),
            _ => None,
        };
        if signature.as_ref().is_some_and(|sig| sig.is_async)
            || matches!(from.kind, hir::ExprKind::Lambda { is_async: true, .. })
        {
            return "an async function".to_owned();
        }
        match &from.kind {
            hir::ExprKind::Lambda { captures, .. } if !captures.is_empty() => {
                return "a capturing lambda".to_owned();
            }
            hir::ExprKind::FuncRef(_) | hir::ExprKind::Lambda { .. } => {}
            _ => {
                return "a value that is not a named function or a capture-free lambda".to_owned();
            }
        }
        if let Some((own, place)) = self.function_of(&from.ty).zip(self.function_of(to)) {
            if own.params.len() < place.params.len()
                && signature
                    .as_ref()
                    .is_some_and(|sig| sig.params.iter().any(|param| param.has_default))
            {
                return "a function with a default parameter whose callback place has extra parameters"
                    .to_owned();
            }
            for (index, (param, expected)) in own.params.iter().zip(&place.params).enumerate() {
                if !self.type_fits(expected, param) {
                    return format!(
                        "a function whose parameter {} has type `{}` but must accept `{}`",
                        index + 1,
                        self.type_name(param),
                        self.type_name(expected)
                    );
                }
            }
            if own.params.len() > place.params.len() {
                return format!(
                    "a function whose parameter {} has no corresponding callback parameter",
                    place.params.len() + 1
                );
            }
            if !self.result_fits(&own.ret, &place) {
                return format!(
                    "a function whose return type `{}` does not fit `{}`",
                    self.type_name(&own.ret),
                    self.type_name(&place.ret)
                );
            }
        }
        "a function that needs an unsupported adapter".to_owned()
    }

    fn report_not_assignable(&mut self, from: &Type, to: &Type, pos: Pos, what: &str) {
        let from_n = self.type_name(from);
        let to_n = self.type_name(to);
        if self.converts_across_spellings(from, to) {
            self.reject_subset(
                RejectionSite::ConversionAcrossSpellings,
                format!(
                    "`T | undefined` and `T | null` do not convert to each other: {} expects `{}`, got `{}`",
                    what, to_n, from_n
                ),
                pos,
            );
            return;
        }
        let class_like = |t: &Type| match t {
            Type::Class(_) | Type::Map(..) | Type::Set(_) => true,
            Type::Nullable(inner, _) => {
                matches!(**inner, Type::Class(_) | Type::Map(..) | Type::Set(_))
            }
            _ => false,
        };
        let from_nominal = match from {
            Type::Nullable(inner, _) => inner.as_ref(),
            other => other,
        };
        let to_nominal = match to {
            Type::Nullable(inner, _) => inner.as_ref(),
            other => other,
        };
        if class_like(from) && class_like(to) {
            let message = format!(
                "nominal types are not interchangeable: {} expects `{}`, got `{}`",
                what, to_n, from_n
            );
            if matches!(&self.apparent_type(from), Type::Nullable(inner, _) if **inner == self.apparent_type(to))
            {
                let message = if from.absence() == Some(crate::types::Absence::Undefined) {
                    format!("{message}; test it with `!== undefined` first")
                } else {
                    message
                };
                self.reject_subset(RejectionSite::NullableNominalAssignment, message, pos);
            } else if !self.ts_nominal_assignable(from, to) {
                let same_class = matches!(
                    (
                        &self.apparent_type(from_nominal),
                        &self.apparent_type(to_nominal)
                    ),
                    (Type::Map(..), Type::Map(..)) | (Type::Set(_), Type::Set(_))
                ) || matches!((&self.apparent_type(from_nominal), &self.apparent_type(to_nominal)), (Type::Class(a), Type::Class(b))
                        if a == b || self.instance_arguments.get(a).zip(self.instance_arguments.get(b))
                            .is_some_and(|((a, _), (b, _))| a == b));
                let mut diagnostic = super::rejection::diagnostic(
                    RejectionSite::IncompatibleNominalAssignment,
                    message,
                    pos,
                );
                if same_class {
                    diagnostic.note = Some(
                        "The type arguments differ. Use the type arguments of the declared type.",
                    );
                }
                self.diags.push(diagnostic);
            } else if matches!((from_nominal, to_nominal), (Type::Class(a), Type::Class(b)) if self.instance_arguments.get(a).zip(self.instance_arguments.get(b)).is_some_and(|((a, _), (b, _))| a == b))
            {
                self.reject_subset(RejectionSite::ErasedNominalTypeArguments, message, pos);
            } else if matches!((from_nominal, to_nominal), (Type::Class(_), Type::Class(_))) {
                self.reject_subset(RejectionSite::DistinctNominalClassAssignment, message, pos);
            } else {
                self.reject_subset(
                    RejectionSite::DistinctNominalContainerAssignment,
                    message,
                    pos,
                );
            }
        } else if from.is_numeric() && to.is_numeric() {
            self.reject_subset(
                RejectionSite::ImplicitNumericAssignment,
                format!(
                    "implicit numeric conversion from `{}` to `{}`; spell it `as {}`",
                    from_n, to_n, to_n
                ),
                pos,
            );
        } else if self.is_value_class(from) && matches!(to, Type::Nullable(_, _)) {
            self.reject_subset(
                RejectionSite::NullableValueClassAssignment,
                format!("value class `{}` cannot be nullable", from_n),
                pos,
            );
        } else {
            // compiler.md §407 rule 6: an `A | null` for an `A` place
            // states the same fix as for a `string` place.
            let alias_place = matches!(
                (self.nullable_alias_context(from), self.apparent_type(to)),
                (Some(alias), Type::StringAlias(place)) if alias == place
            );
            let fix = if self.apparent_type(to) == Type::Str || alias_place {
                self.null_test_fix(&[from])
            } else {
                String::new()
            };
            let message = format!(
                "type mismatch: {} expects `{}`, got `{}`{}",
                what, to_n, from_n, fix
            );
            if matches!((&self.apparent_type(from), &self.apparent_type(to)),
                (Type::Array(element), Type::Array(target))
                if matches!(**element, Type::StringAlias(_)) && **target == Type::Str)
            {
                self.reject_subset(RejectionSite::AliasArrayToStringArray, message, pos);
            } else if matches!((from, to), (Type::StringAlias(_), Type::StringAlias(_))) {
                let compatible = match (&self.apparent_type(from), &self.apparent_type(to)) {
                    (Type::StringAlias(a), Type::StringAlias(b)) => self.string_aliases[a.0]
                        .members
                        .iter()
                        .all(|member| self.string_aliases[b.0].members.contains(member)),
                    _ => false,
                };
                self.reject_subset(
                    if compatible {
                        RejectionSite::AssignmentLiteralAlias
                    } else {
                        RejectionSite::DisjointLiteralAliasAssignment
                    },
                    message,
                    pos,
                );
            } else {
                let site = match (&self.apparent_type(from), &self.apparent_type(to)) {
                    (Type::Enum(_), integer) if self.apparent_type(integer).is_integer() => {
                        RejectionSite::EnumToInteger
                    }
                    (Type::Array(_), Type::FixedArray(..)) => RejectionSite::ArrayToFixedArray,
                    (Type::Func(_), Type::Func(_)) if self.ts_erased_assignable(from, to) => {
                        RejectionSite::FunctionParameterIdentity
                    }
                    (integer, Type::Enum(_))
                        if self.apparent_type(integer).is_integer()
                            && self.ts_erased_assignable(from, to) =>
                    {
                        RejectionSite::IntegerToEnumAssignment
                    }
                    _ if self.ts_erased_assignable(from, to) => {
                        RejectionSite::ErasedAssignableTypeMismatch
                    }
                    _ if matches!(
                        from_nominal,
                        Type::Array(_)
                            | Type::FixedArray(..)
                            | Type::Func(_)
                            | Type::Generator(_)
                            | Type::AsyncHandle(_)
                            | Type::IterResult(_)
                            | Type::Worker(..)
                            | Type::Inbox(_)
                            | Type::Outbox(_)
                    ) && self.ts_nominal_assignable(from, to) =>
                    {
                        RejectionSite::NestedNominalClass
                    }
                    _ => RejectionSite::AssignmentTypeMismatch,
                };
                self.reject_subset(site, message, pos);
            }
        }
    }
}

/// A `Cast` of `value` to `ty`, the conversion node of compiler.md §235
/// rule 5a.
pub(super) fn cast_value(value: hir::Expr, ty: Type) -> hir::Expr {
    let pos = value.pos.clone();
    hir::Expr {
        source_end: 0,
        pending_work: None,
        kind: hir::ExprKind::Cast(Box::new(value)),
        ty,
        pos,
    }
}

/// Makes each `return e;` of `body` into `e; return;` (compiler.md §242
/// rule 3). A lambda in an expression is a separate function, so the walk
/// does not enter expressions.
fn discard_return_values(body: &mut Vec<hir::Stmt>) {
    let mut index = 0;
    while index < body.len() {
        match &mut body[index] {
            hir::Stmt::Return { value, pos } => {
                if let Some(value) = value.take() {
                    let pos = pos.clone();
                    body[index] = hir::Stmt::Expr(value);
                    body.insert(index + 1, hir::Stmt::Return { value: None, pos });
                    index += 1;
                }
            }
            hir::Stmt::If { then, els, .. } => {
                discard_return_values(then);
                if let Some(els) = els {
                    discard_return_values(els);
                }
            }
            hir::Stmt::While { body, .. }
            | hir::Stmt::DoWhile { body, .. }
            | hir::Stmt::ForOf { body, .. }
            | hir::Stmt::GeneratorForOf { body, .. }
            | hir::Stmt::Block(body) => discard_return_values(body),
            hir::Stmt::For { body, step, .. } => {
                discard_return_values(body);
                discard_return_values(step);
            }
            hir::Stmt::Switch { cases, .. } => {
                for case in cases {
                    discard_return_values(&mut case.body);
                }
            }
            hir::Stmt::Try { body, handler, .. } => {
                discard_return_values(body);
                discard_return_values(handler);
            }
            hir::Stmt::Using {
                body, finalizer, ..
            } => {
                discard_return_values(body);
                if let Some(finalizer) = finalizer {
                    discard_return_values(finalizer);
                }
            }
            hir::Stmt::Let { .. }
            | hir::Stmt::Expr(_)
            | hir::Stmt::Break(_)
            | hir::Stmt::Continue(_)
            | hir::Stmt::Throw { .. } => {}
        }
        index += 1;
    }
}

/// The place of a built-in callback, for
/// the leaves of a conditional (compiler.md §242 rule 1a, §244 rule 2).
#[derive(Debug, Clone)]
pub(crate) struct CallbackLeaves {
    /// The parameters of the place without the index.
    pub(crate) params: Vec<Type>,
    /// The result of the place.
    pub(crate) ret: Option<Type>,
    /// The method that takes the callback, as its diagnostics name it.
    pub(crate) method: String,
    /// The place permits a trailing index.
    pub(crate) allow_index: bool,
    /// The method's argument count from the built-in table.
    pub(crate) runtime_arity: usize,
    /// The conditional is a branch of another conditional, which places
    /// the leaves of both.
    pub(crate) nested: bool,
}

impl CallbackLeaves {
    /// The place for a leaf with `arity` parameters: the place with the
    /// trailing index when the leaf takes one parameter more.
    fn place(&self, arity: usize, ret: Type) -> Type {
        let mut place = self.params.clone();
        if self.allow_index && arity == self.params.len() + 1 {
            place.push(Type::I32);
        }
        Type::func(place, ret)
    }
}

/// A parameter of a lambda that the checker makes, with no default.
fn synthetic_param(name: String, ty: &Type, pos: &Pos) -> hir::Param {
    hir::Param {
        optional: false,
        escape_kind: crate::hir::EscapeKind::None,
        default_can_raise: false,
        name,
        ty: ty.clone(),
        default: None,
        foreign_provenance: None,
        pos: pos.clone(),
    }
}

/// The callee of an adapter and the facts that decide it (compiler.md
/// §246 rules 1, 2, and 4).
struct AdapterCallee {
    callee: hir::Callee,
    own: Vec<Type>,
    ret: Type,
    /// The captured const local, as a lambda written in the source has.
    captures: Vec<hir::Capture>,
    /// A generic or generator value takes no adapter.
    refused: bool,
    /// An async function, or a value whose result is an async handle,
    /// takes no adapter. Its handle result names the diagnostic of
    /// compiler.md §247.
    is_async: bool,
    required: Option<usize>,
}

/// The parameters, the result, and the type of an adapter (compiler.md
/// §246 rule 1).
struct AdapterShape {
    params: Vec<Type>,
    ret: Type,
    ty: Type,
    discards: bool,
}
