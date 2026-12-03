//! A call of a getter (compiler.md §381): `o.g(…)` where `g` is an
//! accessor calls the value that the getter returns.

use oxc_ast::ast;

use crate::check::rejection::RejectionSite;
use crate::check::{Checker, FnCtx};
use crate::diag::Pos;
use crate::hir;
use crate::types::{ClassId, Type};

impl<'p> Checker<'p> {
    /// True when a call can take a value of type `ty` as its callee
    /// (compiler.md §381 rule 3). A nullable function type is a callee
    /// here; the indirect call reports it as a nullable call.
    fn getter_value_is_callable(&self, ty: &Type) -> bool {
        let ty = self.apparent_type(ty);
        matches!(ty, Type::Error | Type::GenericUnion(_)) || ty.function_type().is_some()
    }

    /// Rejects a call of a getter whose type is not a function type
    /// (compiler.md §381 rule 3; `tsc` TS6234). Returns true when it
    /// rejects the call.
    fn reject_getter_call(
        &mut self,
        name: &str,
        ty: &Type,
        call: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        prop_pos: Pos,
    ) -> bool {
        if self.getter_value_is_callable(ty) {
            return false;
        }
        let type_name = self.type_name(ty);
        self.reject_subset(
            RejectionSite::GetterCall,
            format!(
                "`{name}` is a getter of type `{type_name}`, not a method; read it with no call: `.{name}`, not `.{name}()`"
            ),
            prop_pos,
        );
        self.check_poisoned_arguments(&call.arguments, fx);
        true
    }

    /// Checks `recv.name(…)` where `name` is an instance accessor of
    /// `class` (compiler.md §381 rules 1 to 4). The receiver is checked
    /// one time by the caller. The read of the getter is the callee of
    /// an indirect call, so the getter runs before the arguments, and
    /// the call runs after them (rule 1).
    pub(super) fn check_getter_call(
        &mut self,
        class: ClassId,
        recv: hir::Expr,
        name: &str,
        call: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        (pos, prop_pos): (Pos, Pos),
    ) -> hir::Expr {
        if let Some(signature) = self.class_sigs[class.0].methods.get(name) {
            let ty = self.member_value_type(class, &signature.ret.clone(), fx);
            if self.reject_getter_call(name, &ty, call, fx, prop_pos.clone()) {
                return self.err_expr(pos);
            }
        }
        // Rule 6: the read keeps each rule of a getter read.
        let value = self.member_on(recv, name, prop_pos, None, fx);
        if self.apparent_type(&value.ty) == Type::Error {
            self.check_poisoned_arguments(&call.arguments, fx);
            return self.err_expr(pos);
        }
        self.check_indirect_call(value, call, fx, pos)
    }

    /// Calls the constraint getter value (compiler.md §396 rules 1 to 3).
    pub(in crate::check) fn check_constraint_getter_call(
        &mut self,
        recv: hir::Expr,
        name: &str,
        ty: Type,
        call: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        (pos, prop_pos): (Pos, Pos),
    ) -> hir::Expr {
        if self.reject_getter_call(name, &ty, call, fx, prop_pos.clone()) {
            return self.err_expr(pos);
        }
        let value = self.member_on(recv, name, prop_pos, None, fx);
        if self.apparent_type(&value.ty) == Type::Error {
            self.check_poisoned_arguments(&call.arguments, fx);
            return self.err_expr(pos);
        }
        let value = super::super::type_rules::cast_value(value, ty);
        self.check_indirect_call(value, call, fx, pos)
    }

    /// Rejects `C.name(…)` where `name` is a static getter of `class`
    /// whose type is not a function type (compiler.md §381 rules 3 and
    /// 5). Returns true when it rejects the call.
    pub(super) fn reject_static_getter_call(
        &mut self,
        class: ClassId,
        name: &str,
        call: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        prop_pos: Pos,
    ) -> bool {
        let Some(signature) = self.class_sigs[class.0].static_methods.get(name) else {
            return false;
        };
        let ty = signature.ret.clone();
        self.reject_getter_call(name, &ty, call, fx, prop_pos)
    }

    /// Awaits the handle of a getter call (compiler.md §381 rule 1). A
    /// value that is not a handle is rejected as the await of a field
    /// call is.
    pub(in crate::check) fn await_getter_call(
        &mut self,
        handle: hir::Expr,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        match self.apparent_type(&handle.ty) {
            Type::AsyncHandle(_) => self.await_call_handle(handle, fx, pos),
            Type::Error => self.err_expr(pos),
            _ => {
                self.reject_subset(
                    RejectionSite::AwaitNonHandle,
                    "await requires a call that returns an async handle",
                    pos.clone(),
                );
                self.err_expr(pos)
            }
        }
    }
}
