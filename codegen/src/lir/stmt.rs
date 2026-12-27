//! Lowering for statements: declarations, conditionals, loops, iteration callbacks, and switch.

use super::fixed_traversal::FixedSubject;
use super::*;

impl<'a, 'm> FunctionBuilder<'a, 'm> {
    pub(super) fn require_expr(&mut self, expr: &hir::Expr) -> Result<l::Operand, LowerError> {
        self.lower_expr(expr)?.ok_or_else(|| {
            self.error(
                &expr.pos,
                format!("void expression used where `{}` is required", expr.ty),
            )
        })
    }

    pub(super) fn lower_statements(&mut self, statements: &[hir::Stmt]) -> Result<(), LowerError> {
        for statement in statements {
            if self.current.is_none() {
                break;
            }
            self.lower_statement(statement)?;
        }
        Ok(())
    }

    pub(super) fn lower_scoped(&mut self, statements: &[hir::Stmt]) -> Result<(), LowerError> {
        self.scopes.push(HashMap::new());
        let result = self.lower_statements(statements);
        if result.is_ok() && self.current.is_some() {
            let pos = statements
                .last()
                .map(stmt_pos)
                .unwrap_or_else(|| self.function.pos.clone());
            self.exit_actions(self.scopes.len() - 1, self.usings.len(), &pos)?;
        }
        self.scopes.pop();
        result
    }

    /// Lowers an expression whose result is discarded. A `Seq` lowers as its
    /// effects and its value, each discarded (compiler.md §201.1 rule 4a).
    pub(super) fn lower_discarded_expr(&mut self, expr: &hir::Expr) -> Result<(), LowerError> {
        if let hir::ExprKind::Seq { effects, value } = &expr.kind {
            for effect in effects {
                self.lower_discarded_expr(effect)?;
            }
            return self.lower_discarded_expr(value);
        }
        let result = if let hir::ExprKind::Call { callee, args, .. } = &expr.kind {
            self.lower_call(callee, args, expr, false)?
        } else if let hir::ExprKind::Assign {
            op,
            target,
            value,
            update,
        } = &expr.kind
        {
            Some(self.lower_assignment(*op, *update, target, value, expr, false)?)
        } else if matches!(
            expr.kind,
            hir::ExprKind::Field { .. } | hir::ExprKind::Index { .. } | hir::ExprKind::Length(_)
        ) {
            self.lower_read_expr(expr, false)?
        } else {
            self.lower_expr(expr)?
        };
        if matches!(&result, Some(l::Operand::Value(id)) if self.values.get(id.0 as usize).is_some_and(|value| value.fresh_owner) && !self.moved_async_owners.contains(id))
            && is_async_owner_type(&l::ValueType::Data(expr.ty.clone()))
        {
            if let Some(value) = result {
                self.discard_owner(
                    hir::AsyncCopySite::DiscardedResult,
                    value,
                    &l::ValueType::Data(expr.ty.clone()),
                    &expr.pos,
                )?;
            }
        }
        Ok(())
    }

    pub(super) fn lower_statement(&mut self, statement: &hir::Stmt) -> Result<(), LowerError> {
        match statement {
            hir::Stmt::Let {
                name,
                ty,
                mutable,
                dispose: _,
                init,
                pos,
            } => {
                let value = self.lower_stored_expr_at(ty, init, pos)?;
                self.declare_binding(
                    name.clone(),
                    l::ValueType::Data(ty.clone()),
                    *mutable,
                    value,
                    pos.clone(),
                    Some(hir::AsyncCopySite::Binding),
                )?;
            }
            hir::Stmt::Expr(expr) => self.lower_discarded_expr(expr)?,
            hir::Stmt::Return { value, pos } => {
                let value = value
                    .as_ref()
                    .map(|value| self.lower_stored_expr_at(&self.function.ret.clone(), value, pos))
                    .transpose()?;
                self.leave(using::Leave::Return(value), pos)?;
            }
            hir::Stmt::If {
                cond,
                then,
                els,
                pos,
            } => self.lower_if(cond, then, els.as_deref().unwrap_or(&[]), pos)?,
            hir::Stmt::While { cond, body, pos } => self.lower_while(cond, body, pos)?,
            hir::Stmt::DoWhile { body, cond, pos } => self.lower_do_while(body, cond, pos)?,
            hir::Stmt::For {
                init,
                cond,
                step,
                body,
                pos,
            } => self.lower_for(init.as_deref(), cond.as_ref(), step, body, pos)?,
            hir::Stmt::GeneratorForOf {
                name,
                ty,
                mutable,
                subject,
                body,
                pos,
            } => {
                self.lower_generator_for_of(name, ty, *mutable, subject, body, pos)?;
            }
            hir::Stmt::ForOf {
                name,
                ty,
                subject,
                kind,
                body,
                pos,
            } => self.lower_for_of(name, ty, subject, *kind, body, pos)?,
            hir::Stmt::Switch { disc, cases, pos } => {
                self.lower_switch(disc, cases, pos)?;
            }
            hir::Stmt::Break(pos) => self.leave(using::Leave::Break, pos)?,
            hir::Stmt::Continue(pos) => self.leave(using::Leave::Continue, pos)?,
            hir::Stmt::Block(statements) => self.lower_scoped(statements)?,
            hir::Stmt::Throw { value, pos } => self.lower_throw(value, pos)?,
            hir::Stmt::Try {
                body,
                binding,
                handler,
                pos,
            } => self.lower_try(body, binding.as_ref(), handler, pos)?,
            hir::Stmt::Using {
                bindings,
                body,
                finalizer,
                pos,
            } => self.lower_using(bindings, body, finalizer.as_deref(), pos)?,
        }
        Ok(())
    }

    fn lower_if(
        &mut self,
        cond: &hir::Expr,
        then: &[hir::Stmt],
        els: &[hir::Stmt],
        pos: &Pos,
    ) -> Result<(), LowerError> {
        if let hir::ExprKind::Bool(value) = cond.kind {
            let taken = self.new_block(
                Vec::new(),
                Some(if value { "if.then" } else { "if.else" }.to_string()),
            );
            self.terminate(branch(taken), pos)?;
            self.current = Some(taken);
            return self.lower_scoped(if value { then } else { els });
        }
        let condition = self.require_expr(cond)?;
        let branch_state = self.binding_snapshot();
        let then_block = self.new_block(Vec::new(), Some("if.then".to_string()));
        let else_block = self.new_block(Vec::new(), Some("if.else".to_string()));
        self.terminate(
            l::Terminator::ConditionalBranch {
                condition,
                then_target: target(then_block, Vec::new()),
                else_target: target(else_block, Vec::new()),
            },
            pos,
        )?;
        self.current = Some(then_block);
        self.lower_scoped(then)?;
        let then_end = self.current;
        let then_state = self.binding_snapshot();
        self.restore_bindings(&branch_state);
        self.current = Some(else_block);
        self.lower_scoped(els)?;
        let else_end = self.current;
        let else_state = self.binding_snapshot();
        if then_end.is_none() && else_end.is_none() {
            self.current = None;
            return Ok(());
        }
        let join = self.new_state_block(Vec::new(), Some("if.join".to_string()), &[]);
        for (end, state) in [(then_end, then_state), (else_end, else_state)] {
            let Some(end) = end else { continue };
            self.restore_bindings(&state);
            self.current = Some(end);
            let edge = self.block_target(join, Vec::new())?;
            self.terminate(l::Terminator::Branch(edge), pos)?;
        }
        self.enter_block(join)?;
        Ok(())
    }

    fn lower_while(
        &mut self,
        cond: &hir::Expr,
        body: &[hir::Stmt],
        pos: &Pos,
    ) -> Result<(), LowerError> {
        let header = self.new_state_block(Vec::new(), Some("while.cond".to_string()), &[]);
        let body_block = self.new_block(Vec::new(), Some("while.body".to_string()));
        let exit = self.new_state_block(Vec::new(), Some("while.exit".to_string()), &[]);
        let edge = self.block_target(header, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), pos)?;
        self.enter_block(header)?;
        let condition = self.require_expr(cond)?;
        let exit_target = self.block_target(exit, Vec::new())?;
        self.terminate(
            match cond.kind {
                hir::ExprKind::Bool(true) => branch(body_block),
                hir::ExprKind::Bool(false) => l::Terminator::Branch(exit_target),
                _ => l::Terminator::ConditionalBranch {
                    condition,
                    then_target: target(body_block, Vec::new()),
                    else_target: exit_target,
                },
            },
            pos,
        )?;
        self.controls.push(self.control(exit, Some(header)));
        if self.block_reachable(body_block) {
            self.current = Some(body_block);
            self.lower_scoped(body)?;
            if self.current.is_some() {
                let edge = self.block_target(header, Vec::new())?;
                self.terminate(l::Terminator::Branch(edge), pos)?;
            }
        } else {
            self.current = None;
        }
        self.controls.pop();
        if self.block_reachable(exit) {
            self.enter_block(exit)?;
        } else {
            self.current = None;
        }
        Ok(())
    }

    /// `do…while` (`compiler.md` §203.1 rule 5): the body block first,
    /// then the test block, which branches back to the body. `continue`
    /// targets the test block.
    fn lower_do_while(
        &mut self,
        body: &[hir::Stmt],
        cond: &hir::Expr,
        pos: &Pos,
    ) -> Result<(), LowerError> {
        let body_block = self.new_state_block(Vec::new(), Some("do.body".to_string()), &[]);
        let test_block = self.new_state_block(Vec::new(), Some("do.cond".to_string()), &[]);
        let exit = self.new_state_block(Vec::new(), Some("do.exit".to_string()), &[]);
        let edge = self.block_target(body_block, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), pos)?;
        self.enter_block(body_block)?;
        self.controls.push(self.control(exit, Some(test_block)));
        self.lower_scoped(body)?;
        if self.current.is_some() {
            let edge = self.block_target(test_block, Vec::new())?;
            self.terminate(l::Terminator::Branch(edge), pos)?;
        }
        self.controls.pop();
        if self.block_reachable(test_block) {
            self.enter_block(test_block)?;
            let condition = self.require_expr(cond)?;
            let body_target = self.block_target(body_block, Vec::new())?;
            let exit_target = self.block_target(exit, Vec::new())?;
            self.terminate(
                match cond.kind {
                    hir::ExprKind::Bool(true) => l::Terminator::Branch(body_target),
                    hir::ExprKind::Bool(false) => l::Terminator::Branch(exit_target),
                    _ => l::Terminator::ConditionalBranch {
                        condition,
                        then_target: body_target,
                        else_target: exit_target,
                    },
                },
                pos,
            )?;
        } else {
            self.current = None;
        }
        // A `do…while (true)` with no reachable `break` has no exit edge
        // (compiler.md §164 rule 3).
        if self.block_reachable(exit) {
            self.enter_block(exit)?;
        } else {
            self.current = None;
        }
        Ok(())
    }

    fn lower_for(
        &mut self,
        init: Option<&hir::Stmt>,
        cond: Option<&hir::Expr>,
        step: &[hir::Stmt],
        body: &[hir::Stmt],
        pos: &Pos,
    ) -> Result<(), LowerError> {
        self.scopes.push(HashMap::new());
        if let Some(init) = init {
            self.lower_statement(init)?;
        }
        let header = self.new_state_block(Vec::new(), Some("for.cond".to_string()), &[]);
        let body_block = self.new_block(Vec::new(), Some("for.body".to_string()));
        let step_block = self.new_state_block(Vec::new(), Some("for.step".to_string()), &[]);
        let exit = self.new_state_block(Vec::new(), Some("for.exit".to_string()), &[]);
        let edge = self.block_target(header, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), pos)?;
        self.enter_block(header)?;
        if let Some(cond) = cond {
            let condition = self.require_expr(cond)?;
            let exit_target = self.block_target(exit, Vec::new())?;
            self.terminate(
                match cond.kind {
                    hir::ExprKind::Bool(true) => branch(body_block),
                    hir::ExprKind::Bool(false) => l::Terminator::Branch(exit_target),
                    _ => l::Terminator::ConditionalBranch {
                        condition,
                        then_target: target(body_block, Vec::new()),
                        else_target: exit_target,
                    },
                },
                pos,
            )?;
        } else {
            self.terminate(branch(body_block), pos)?;
        }
        self.controls.push(self.control(exit, Some(step_block)));
        if self.block_reachable(body_block) {
            self.current = Some(body_block);
            self.lower_scoped(body)?;
            if self.current.is_some() {
                let edge = self.block_target(step_block, Vec::new())?;
                self.terminate(l::Terminator::Branch(edge), pos)?;
            }
        } else {
            self.current = None;
        }
        let step_reachable = self.block_reachable(step_block);
        if step_reachable {
            self.enter_block(step_block)?;
            self.lower_scoped(step)?;
            if self.current.is_some() {
                let edge = self.block_target(header, Vec::new())?;
                self.terminate(l::Terminator::Branch(edge), pos)?;
            }
        } else {
            self.current = None;
        }
        self.controls.pop();
        // A `for` with no condition or literal `true`, and no reachable
        // `break`, has no exit edge (compiler.md §164 rule 3).
        let exit_reachable = self.block_reachable(exit);
        if exit_reachable {
            self.enter_block(exit)?;
            self.exit_actions(self.scopes.len() - 1, self.usings.len(), pos)?;
        } else {
            self.current = None;
        }
        self.scopes.pop();
        Ok(())
    }

    fn lower_generator_for_of(
        &mut self,
        name: &str,
        ty: &Type,
        mutable: bool,
        subject: &hir::Expr,
        body: &[hir::Stmt],
        pos: &Pos,
    ) -> Result<(), LowerError> {
        let value = self.lower_stored_expr_at(&subject.ty, subject, pos)?;
        self.scopes.push(HashMap::new());
        let holder_name = "<generator for-of owner>";
        let (holder, _) = self.declare_binding(
            holder_name.to_string(),
            l::ValueType::Data(subject.ty.clone()),
            false,
            value,
            pos.clone(),
            Some(hir::AsyncCopySite::Binding),
        )?;
        let header =
            self.new_state_block(Vec::new(), Some("generator-for-of.next".to_string()), &[]);
        let body_block = self.new_block(Vec::new(), Some("generator-for-of.body".to_string()));
        let exhausted = self.new_state_block(
            Vec::new(),
            Some("generator-for-of.exhausted".to_string()),
            &[],
        );
        let consumer_exit = self.new_state_block(
            Vec::new(),
            Some("generator-for-of.consumer-exit".to_string()),
            &[],
        );
        let exit = self.new_state_block(Vec::new(), Some("generator-for-of.exit".to_string()), &[]);
        let edge = self.block_target(header, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), pos)?;
        self.enter_block(header)?;
        let mut receiver = subject.clone();
        receiver.kind = hir::ExprKind::Local(holder_name.to_string(), subject.ty.clone(), false);
        let step_ty = Type::iter_result(ty.clone());
        let mut next = subject.clone();
        next.kind = hir::ExprKind::Call {
            reference_writes: Vec::new(),
            box_fill: false,
            callee: hir::Callee::Method {
                recv: Box::new(receiver),
                name: hir::Symbol::from_full_text("next"),
            },
            args: Vec::new(),
        };
        next.ty = step_ty.clone();
        next.pos = pos.clone();
        let step = self.require_expr(&next)?;
        self.scopes.push(HashMap::new());
        let step_name = "<generator for-of step>";
        let (step_binding, _) = self.declare_binding(
            step_name.to_string(),
            l::ValueType::Data(step_ty.clone()),
            false,
            step,
            pos.clone(),
            Some(hir::AsyncCopySite::Binding),
        )?;
        let field = |name: &str, ty: Type| {
            let mut local = subject.clone();
            local.kind = hir::ExprKind::Local(step_name.to_string(), step_ty.clone(), false);
            local.ty = step_ty.clone();
            local.pos = pos.clone();
            let mut expression = local.clone();
            expression.kind = hir::ExprKind::Field {
                obj: Box::new(local),
                name: name.to_string(),
            };
            expression.ty = ty;
            expression
        };
        let done = self.require_expr(&field("done", Type::Bool))?;
        let exit_edge = self.block_target(exhausted, Vec::new())?;
        self.terminate(
            l::Terminator::ConditionalBranch {
                condition: done,
                then_target: exit_edge,
                else_target: target(body_block, Vec::new()),
            },
            pos,
        )?;
        let mut control = self.control(consumer_exit, Some(header));
        control.scope_depth -= 1;
        self.controls.push(control);
        self.begin_generator_consumer(holder, pos);
        self.current = Some(body_block);
        let element = self.require_expr(&field("value", ty.clone()))?;
        self.declare_binding(
            name.to_string(),
            l::ValueType::Data(ty.clone()),
            mutable,
            element,
            pos.clone(),
            Some(hir::AsyncCopySite::Binding),
        )?;
        self.lower_scoped(body)?;
        if self.current.is_some() {
            self.exit_actions(self.scopes.len() - 1, self.usings.len(), pos)?;
            let edge = self.block_target(header, Vec::new())?;
            self.terminate(l::Terminator::Branch(edge), pos)?;
        }
        self.controls.pop();
        self.end_generator_consumer(pos)?;
        self.scopes.pop();
        for path in [exhausted, consumer_exit] {
            if self.block_reachable(path) {
                self.enter_block(path)?;
                if path == exhausted {
                    let step = self.read_binding(step_binding, pos)?;
                    self.release_owner(step, &l::ValueType::Data(step_ty.clone()), pos)?;
                }
                let edge = self.block_target(exit, Vec::new())?;
                self.terminate(l::Terminator::Branch(edge), pos)?;
            }
        }
        self.enter_block(exit)?;
        self.exit_actions(self.scopes.len() - 1, self.usings.len(), pos)?;
        self.scopes.pop();
        Ok(())
    }

    fn lower_for_of(
        &mut self,
        name: &str,
        ty: &Type,
        subject: &hir::Expr,
        kind: hir::ForOfKind,
        body: &[hir::Stmt],
        pos: &Pos,
    ) -> Result<(), LowerError> {
        self.scopes.push(HashMap::new());
        let (cursor, fixed_subject) = match convert_for_of(kind) {
            Some(kind) => {
                let value = self.require_expr(subject)?;
                self.own_for_of_subject(subject, &value, pos)?;
                let traps = convert_traps(&subject.statement_read_sites(self.lowering.hir));
                let bound = l::IteratorBoundKind::Live;
                let cursor = self.create_iterator(value, kind, ty.clone(), bound, pos, traps)?;
                (Some(cursor), None)
            }
            None => (None, Some(self.fixed_subject(subject, pos)?)),
        };
        let (cursor_binding, bound) = match cursor {
            Some((iterator_type, iterator)) => {
                let bound = self.iterator_bound(&iterator, pos)?;
                let binding =
                    self.declare_hidden_binding("<for-of cursor>", iterator_type, iterator);
                (Some(binding), bound)
            }
            None => (None, self.fixed_bound(&subject.ty, pos)?),
        };
        let index = i32_constant(0);
        let index_binding =
            self.declare_hidden_binding("<for-of index>", l::ValueType::Data(Type::I32), index);
        let bound_binding =
            self.declare_hidden_binding("<for-of bound>", l::ValueType::Data(Type::I32), bound);
        let mut traversal = vec![index_binding, bound_binding];
        traversal.extend(cursor_binding);
        traversal.extend(fixed_subject.iter().flat_map(FixedSubject::kept_bindings));
        let header = self.new_state_block(Vec::new(), Some("for-of.cond".to_string()), &traversal);
        let body_block = self.new_block(Vec::new(), Some("for-of.body".to_string()));
        let step_block =
            self.new_state_block(Vec::new(), Some("for-of.step".to_string()), &traversal);
        let exit = self.new_state_block(Vec::new(), Some("for-of.exit".to_string()), &[]);
        let edge = self.block_target(header, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), pos)?;
        self.enter_block(header)?;
        let more = self.traversal_has_next(cursor_binding, index_binding, bound_binding, pos)?;
        let exit_target = self.block_target(exit, Vec::new())?;
        self.terminate(
            l::Terminator::ConditionalBranch {
                condition: more,
                then_target: target(body_block, Vec::new()),
                else_target: exit_target,
            },
            pos,
        )?;
        self.controls.push(self.control(exit, Some(step_block)));
        self.current = Some(body_block);
        let index = self.read_binding(index_binding, pos)?;
        let value = match (&fixed_subject, cursor_binding) {
            (Some(fixed), _) => self.fixed_element(fixed, index, ty, pos)?,
            (None, Some(cursor_binding)) => {
                let cursor = self.read_binding(cursor_binding, pos)?;
                let bound = self.read_binding(bound_binding, pos)?;
                self.emit(
                    l::InstructionKind::IteratorValue,
                    vec![cursor, index, bound],
                    Some(l::ValueType::Data(ty.clone())),
                    false,
                    Vec::new(),
                    pos.clone(),
                )?
                .ok_or_else(|| self.error(pos, "iterator value produced no value"))?
            }
            (None, None) => return Err(self.error(pos, "a traversal has no cursor")),
        };
        self.scopes.push(HashMap::new());
        self.declare_binding(
            name.to_string(),
            l::ValueType::Data(ty.clone()),
            true,
            value,
            pos.clone(),
            Some(hir::AsyncCopySite::ForOfBinding),
        )?;
        self.lower_scoped(body)?;
        if self.current.is_some() {
            self.exit_actions(self.scopes.len() - 1, self.usings.len(), pos)?;
        }
        self.scopes.pop();
        if self.current.is_some() {
            let edge = self.block_target(step_block, Vec::new())?;
            self.terminate(l::Terminator::Branch(edge), pos)?;
        }
        let step_reachable = self.block_reachable(step_block);
        if step_reachable {
            self.enter_block(step_block)?;
            let index = self.read_binding(index_binding, pos)?;
            if let Some(cursor_binding) = cursor_binding {
                self.advance_cursor(cursor_binding, &index, bound_binding, pos)?;
            }
            let next_index = self
                .emit(
                    l::InstructionKind::Binary(l::BinaryOp::Add),
                    vec![
                        index,
                        l::Operand::Constant(l::Constant {
                            ty: Type::I32,
                            kind: l::ConstantKind::Integer(1),
                        }),
                    ],
                    Some(l::ValueType::Data(Type::I32)),
                    false,
                    Vec::new(),
                    pos.clone(),
                )?
                .expect("advanced iterator index");
            self.bindings[index_binding.0].value = Some(next_index);
            let edge = self.block_target(header, Vec::new())?;
            self.terminate(l::Terminator::Branch(edge), pos)?;
        }
        self.controls.pop();
        self.enter_block(exit)?;
        self.exit_actions(self.scopes.len() - 1, self.usings.len(), pos)?;
        if let Some(fixed) = &fixed_subject {
            self.finish_fixed_subject(fixed, pos)?;
        }
        self.scopes.pop();
        Ok(())
    }

    pub(super) fn iterator_bound(
        &mut self,
        iterator: &l::Operand,
        pos: &Pos,
    ) -> Result<l::Operand, LowerError> {
        self.emit(
            l::InstructionKind::IteratorBound,
            vec![iterator.clone()],
            Some(l::ValueType::Data(Type::I32)),
            false,
            Vec::new(),
            pos.clone(),
        )?
        .ok_or_else(|| self.error(pos, "iterator bound produced no value"))
    }

    /// Tests the next step of a traversal. A traversal with no cursor compares
    /// its index with its bound.
    pub(super) fn traversal_has_next(
        &mut self,
        cursor: Option<BindingId>,
        index: BindingId,
        bound: BindingId,
        pos: &Pos,
    ) -> Result<l::Operand, LowerError> {
        let index = self.read_binding(index, pos)?;
        let bound = self.read_binding(bound, pos)?;
        let (kind, operands) = match cursor {
            Some(cursor) => (
                l::InstructionKind::IteratorHasNext,
                vec![self.read_binding(cursor, pos)?, index, bound],
            ),
            None => (
                l::InstructionKind::Binary(l::BinaryOp::Lt),
                vec![index, bound],
            ),
        };
        self.emit(
            kind,
            operands,
            Some(l::ValueType::Data(Type::Bool)),
            false,
            Vec::new(),
            pos.clone(),
        )?
        .ok_or_else(|| self.error(pos, "traversal condition produced no value"))
    }

    pub(super) fn advance_cursor(
        &mut self,
        cursor: BindingId,
        index: &l::Operand,
        bound: BindingId,
        pos: &Pos,
    ) -> Result<(), LowerError> {
        let iterator_type = self.bindings[cursor.0].ty.clone();
        let operands = vec![
            self.read_binding(cursor, pos)?,
            index.clone(),
            self.read_binding(bound, pos)?,
        ];
        let advanced = self
            .emit(
                l::InstructionKind::IteratorAdvance,
                operands,
                Some(iterator_type),
                false,
                Vec::new(),
                pos.clone(),
            )?
            .ok_or_else(|| self.error(pos, "advanced iterator produced no value"))?;
        self.bindings[cursor.0].value = Some(advanced);
        Ok(())
    }

    pub(super) fn create_iterator(
        &mut self,
        subject: l::Operand,
        kind: l::ForOfKind,
        element: Type,
        bound: l::IteratorBoundKind,
        pos: &Pos,
        traps: Vec<l::Trap>,
    ) -> Result<(l::ValueType, l::Operand), LowerError> {
        let iterator_type = l::ValueType::Iterator(l::IteratorType { kind, element });
        let iterator = self
            .emit(
                l::InstructionKind::IteratorCreate { kind, bound },
                vec![subject],
                Some(iterator_type.clone()),
                false,
                traps,
                pos.clone(),
            )?
            .expect("iterator result");
        Ok((iterator_type, iterator))
    }

    fn lower_static_callback(
        &mut self,
        callback: &hir::Expr,
    ) -> Result<StaticCallback, LowerError> {
        let Type::Func(_) = &callback.ty else {
            return Err(self.error(&callback.pos, "static callback is not function-typed"));
        };
        // compiler.md §373 rule 3: an async callback is called through its
        // function value, which creates the handle of each call.
        let async_callback = match &callback.kind {
            hir::ExprKind::Lambda { is_async, .. } => *is_async,
            hir::ExprKind::FuncRef(name) => self.lowering.lookup.has_async_function(name),
            _ => false,
        };
        if async_callback {
            return Ok(StaticCallback {
                target: l::CallTargetKind::Indirect,
                callable: Some(self.require_expr(callback)?),
                ty: callback.ty.clone(),
                place: callback.ty.clone(),
            });
        }
        match &callback.kind {
            hir::ExprKind::FuncRef(name) => {
                let function = self
                    .lowering
                    .free_functions
                    .get(name)
                    .map(|record| record.id)
                    .ok_or_else(|| {
                        self.error(
                            &callback.pos,
                            format!("unknown callback function `{}`", name.source_name()),
                        )
                    })?;
                let _ = self.require_expr(callback)?;
                Ok(StaticCallback {
                    target: l::CallTargetKind::Function(function),
                    callable: None,
                    ty: callback.ty.clone(),
                    place: callback.ty.clone(),
                })
            }
            hir::ExprKind::Lambda {
                params,
                ret,
                body,
                captures,
                ..
            } => {
                let (function, callable) =
                    self.lower_lambda_with_id(params, ret, body, captures, callback)?;
                Ok(StaticCallback {
                    target: l::CallTargetKind::StaticClosure(function),
                    callable: Some(callable),
                    ty: callback.ty.clone(),
                    place: callback.ty.clone(),
                })
            }
            // compiler.md §235 rule 5c: a converted lambda or named function
            // keeps the static call, and the call binds each operand to the
            // own parameter type of the callback.
            hir::ExprKind::Cast(inner)
                if matches!(
                    inner.kind,
                    hir::ExprKind::FuncRef(_) | hir::ExprKind::Lambda { .. }
                ) =>
            {
                let own = self.lower_static_callback(inner)?;
                Ok(StaticCallback {
                    place: callback.ty.clone(),
                    ..own
                })
            }
            _ => Ok(StaticCallback {
                target: l::CallTargetKind::Indirect,
                callable: Some(self.require_expr(callback)?),
                ty: callback.ty.clone(),
                place: callback.ty.clone(),
            }),
        }
    }

    fn emit_static_callback_call(
        &mut self,
        callback: &StaticCallback,
        callable: Option<l::Operand>,
        arguments: Vec<l::Operand>,
        traps: Vec<l::Trap>,
        pos: &Pos,
    ) -> Result<Option<l::Operand>, LowerError> {
        let Type::Func(signature) = &callback.ty else {
            return Err(self.error(pos, "static callback type is not callable"));
        };
        let mut operands = Vec::with_capacity(arguments.len() + usize::from(callable.is_some()));
        let mut parameter_types = Vec::with_capacity(operands.capacity());
        if let Some(callable) = callable {
            operands.push(callable);
            parameter_types.push(l::ValueType::Data(callback.ty.clone()));
        }
        // compiler.md §235 rule 5c: the one binding of each operand of the
        // place type to the own parameter type of the callback. An operand
        // whose parameter type is its `| null` form has one representation,
        // so it passes with no coercion and no new value.
        for (argument, parameter) in arguments.into_iter().zip(&signature.params) {
            let actual = self.operand_type(&argument, pos)?;
            let same = matches!(&actual, l::ValueType::Data(actual)
            if super::verify_instruction::handle_null_widening(actual, parameter, |class| {
                self.lowering
                    .hir
                    .classes
                    .get(class.0)
                    .is_some_and(|class| class.is_value)
            }));
            operands.push(if same {
                argument
            } else {
                self.coerce_operand(argument, l::ValueType::Data(parameter.clone()), pos)?
            });
        }
        parameter_types.extend(signature.params.iter().cloned().map(l::ValueType::Data));
        let return_type =
            (signature.ret != Type::Void).then(|| l::ValueType::Data(signature.ret.clone()));
        let result = self.emit(
            l::InstructionKind::Call(l::CallTarget {
                position: l::CallPosition::None,
                kind: callback.target.clone(),
                parameter_types,
                return_type: return_type.clone(),
            }),
            operands,
            return_type,
            true,
            traps,
            pos.clone(),
        )?;
        // The result takes the result type of the place.
        match (result, &callback.place) {
            (Some(result), Type::Func(place)) if place.ret != signature.ret => Ok(Some(
                self.coerce_operand(result, l::ValueType::Data(place.ret.clone()), pos)?,
            )),
            (result, _) => Ok(result),
        }
    }

    /// Pushes into the result of a static `map` or `filter`. The result has
    /// the capacity of the captured bound, and the loop runs at most that
    /// many steps with one push each, so the push is reserved
    /// (`compiler.md` §342 rule 10b).
    fn emit_static_array_push(
        &mut self,
        array: l::Operand,
        value: l::Operand,
        pos: &Pos,
    ) -> Result<(), LowerError> {
        let traps = self.read_lifetime(&self.operand_type(&array, pos)?, pos);
        self.emit(
            l::InstructionKind::Call(l::CallTarget {
                position: l::CallPosition::None,
                kind: l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayPushReserved),
                parameter_types: Vec::new(),
                return_type: Some(l::ValueType::Data(Type::I32)),
            }),
            vec![array, value],
            Some(l::ValueType::Data(Type::I32)),
            true,
            traps,
            pos.clone(),
        )?;
        Ok(())
    }

    /// Stores a kept element of an in-place `filter` at the count, then
    /// adds one to the count (`compiler.md` §359 rule 7).
    fn emit_kept_store(
        &mut self,
        array: l::Operand,
        kept_binding: BindingId,
        value: l::Operand,
        pos: &Pos,
    ) -> Result<(), LowerError> {
        let array_type = self.operand_type(&array, pos)?;
        let count = self.read_binding(kept_binding, pos)?;
        // compiler.md §359 rule 12: the store carries the lifetime site of
        // the array.
        let traps = self.read_lifetime(&array_type, pos);
        self.emit(
            l::InstructionKind::Call(l::CallTarget {
                position: l::CallPosition::None,
                kind: l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayStoreKept),
                parameter_types: Vec::new(),
                return_type: None,
            }),
            vec![array, count.clone(), value],
            None,
            false,
            traps,
            pos.clone(),
        )?;
        let next = self
            .emit(
                l::InstructionKind::Binary(l::BinaryOp::Add),
                vec![count, i32_constant(1)],
                Some(l::ValueType::Data(Type::I32)),
                false,
                Vec::new(),
                pos.clone(),
            )?
            .ok_or_else(|| self.error(pos, "advanced kept count produced no value"))?;
        self.bindings[kept_binding.0].value = Some(next);
        Ok(())
    }

    /// The end step of an in-place `filter` (`compiler.md` §359 rule 8).
    fn emit_kept_end(
        &mut self,
        array: l::Operand,
        kept_binding: BindingId,
        pos: &Pos,
    ) -> Result<(), LowerError> {
        let array_type = self.operand_type(&array, pos)?;
        let count = self.read_binding(kept_binding, pos)?;
        let traps = self.read_lifetime(&array_type, pos);
        self.emit(
            l::InstructionKind::Call(l::CallTarget {
                position: l::CallPosition::None,
                kind: l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayTruncateKept),
                parameter_types: Vec::new(),
                return_type: None,
            }),
            vec![array, count],
            None,
            true,
            traps,
            pos.clone(),
        )?;
        Ok(())
    }

    fn lower_reduce_seed(
        &mut self,
        operation: hir::ArrFn,
        args: &[hir::Expr],
        expr: &hir::Expr,
    ) -> Result<Option<l::Operand>, LowerError> {
        if !matches!(operation, hir::ArrFn::Reduce | hir::ArrFn::ReduceRight) {
            return Ok(None);
        }
        let initial = args
            .get(2)
            .ok_or_else(|| self.error(&expr.pos, "reduce has no initial value"))?;
        let value = self.require_expr(initial)?;
        self.coerce_operand(value, l::ValueType::Data(expr.ty.clone()), &initial.pos)
            .map(Some)
    }

    pub(super) fn lower_static_array_callback(
        &mut self,
        operation: hir::ArrFn,
        args: &[hir::Expr],
        expr: &hir::Expr,
    ) -> Result<Option<l::Operand>, LowerError> {
        let Some(subject) = args.first() else {
            return Err(self.error(&expr.pos, "static Array callback has no receiver"));
        };
        let Some(callback_expr) = args.get(1) else {
            return Err(self.error(&expr.pos, "static Array callback has no callback"));
        };
        let (Type::Array(element) | Type::FixedArray(element, _)) = &subject.ty else {
            return Err(self.error(&subject.pos, "static callback receiver is not an array"));
        };
        let element = (**element).clone();
        let (fixed_subject, subject_value) = if matches!(subject.ty, Type::FixedArray(..)) {
            (Some(self.fixed_subject(subject, &expr.pos)?), None)
        } else {
            (None, Some(self.require_expr(subject)?))
        };
        // A seed can suspend, and a closure cannot live across a suspension
        // (compiler.md §220.1 rule 10b).
        let own_callback = match &callback_expr.kind {
            hir::ExprKind::Cast(inner) => inner,
            _ => callback_expr,
        };
        let (callback, initial) = if matches!(own_callback.kind, hir::ExprKind::Lambda { .. }) {
            let initial = self.lower_reduce_seed(operation, args, expr)?;
            (self.lower_static_callback(callback_expr)?, initial)
        } else {
            let callback = self.lower_static_callback(callback_expr)?;
            (callback, self.lower_reduce_seed(operation, args, expr)?)
        };
        let Type::Func(callback_type) = &callback.ty else {
            unreachable!("static callback type was checked")
        };
        let indexed_arity = operation.callback_index_arity();
        let indexed = indexed_arity == Some(callback_type.params.len());
        if !indexed && indexed_arity.is_some_and(|arity| callback_type.params.len() + 1 != arity) {
            return Err(self.error(&callback_expr.pos, "static callback arity is invalid"));
        }

        let expression_traps = convert_traps(
            &expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload),
        );
        let reverse = operation == hir::ArrFn::ReduceRight;
        let kind = if reverse {
            l::ForOfKind::ArrayValuesReverse
        } else {
            l::ForOfKind::ArrayValues
        };
        let cursor = subject_value
            .as_ref()
            .map(|subject_value| {
                self.create_iterator(
                    subject_value.clone(),
                    kind,
                    element.clone(),
                    l::IteratorBoundKind::Fixed,
                    &expr.pos,
                    expression_traps
                        .clone()
                        .into_iter()
                        .filter(|trap| matches!(trap.kind, l::TrapKind::DevOnlyLifetime(0)))
                        .collect(),
                )
            })
            .transpose()?;
        for mut trap in expression_traps.clone() {
            if let l::TrapKind::DevOnlyLifetime(index) = trap.kind {
                if index != 0 {
                    let value = initial.as_ref().filter(|_| index == 2).ok_or_else(|| {
                        self.error(&trap.pos, "static callback lifetime operand is missing")
                    })?;
                    trap.kind = l::TrapKind::DevOnlyLifetime(0);
                    let value_type = self.operand_type(value, &args[index].pos)?;
                    self.emit(
                        l::InstructionKind::Copy,
                        vec![value.clone()],
                        Some(value_type),
                        false,
                        vec![trap],
                        args[index].pos.clone(),
                    )?;
                }
            }
        }
        let reverse_index_iterator = match &subject_value {
            Some(subject_value) if reverse && indexed => Some(self.create_iterator(
                subject_value.clone(),
                l::ForOfKind::ArrayKeysReverse,
                Type::I32,
                l::IteratorBoundKind::Fixed,
                &expr.pos,
                convert_traps(&subject.statement_read_sites(self.lowering.hir)),
            )?),
            _ => None,
        };
        let bound = match &cursor {
            Some((_, iterator)) => self.iterator_bound(iterator, &expr.pos)?,
            None => self.fixed_bound(&subject.ty, &expr.pos)?,
        };
        let call_traps = expression_traps
            .clone()
            .into_iter()
            .filter(|trap| matches!(trap.kind, l::TrapKind::Call | l::TrapKind::Raise(_)))
            .collect::<Vec<_>>();
        // The capacity allocation is not a raise site; the callback call is.
        let allocation_traps = call_traps
            .iter()
            .filter(|trap| trap.kind == l::TrapKind::Call)
            .cloned()
            .collect::<Vec<_>>();

        // compiler.md §359 rule 1: an in-place `filter` writes into the
        // buffer of its receiver, and its result is the receiver.
        let in_place = operation == hir::ArrFn::Filter
            && !self.function.is_generator
            && !self.function.is_async
            && self
                .lowering
                .in_place_filters
                .contains(&in_place_filter::filter_key(&expr.pos, &callback_expr.pos));
        let output = if in_place {
            subject_value.clone()
        } else if matches!(operation, hir::ArrFn::Map | hir::ArrFn::Filter) {
            let Type::Array(output_element) = &expr.ty else {
                return Err(self.error(&expr.pos, "Array producer result is not an array"));
            };
            Some(
                self.emit(
                    l::InstructionKind::ArrayWithCapacity,
                    vec![bound.clone()],
                    Some(l::ValueType::Data(Type::Array(output_element.clone()))),
                    false,
                    allocation_traps,
                    expr.pos.clone(),
                )?
                .expect("capacity array result"),
            )
        } else {
            None
        };
        let initial_result = match operation {
            hir::ArrFn::Map | hir::ArrFn::Filter => output.clone(),
            hir::ArrFn::Reduce | hir::ArrFn::ReduceRight => initial,
            hir::ArrFn::Some => Some(bool_constant(false)),
            hir::ArrFn::Every => Some(bool_constant(true)),
            hir::ArrFn::FindIndex => Some(i32_constant(-1)),
            hir::ArrFn::ForEach => None,
            _ => return Err(self.error(&expr.pos, "unsupported static Array callback operation")),
        };

        self.scopes.push(HashMap::new());
        let cursor_binding = cursor.map(|(iterator_type, iterator)| {
            self.declare_hidden_binding("<array callback cursor>", iterator_type, iterator)
        });
        let reverse_index_binding = reverse_index_iterator.map(|(ty, iterator)| {
            self.declare_hidden_binding("<array callback reverse index>", ty, iterator)
        });
        let callable_binding = callback.callable.clone().map(|callable| {
            self.declare_hidden_binding(
                "<array callback callable>",
                l::ValueType::Data(callback.ty.clone()),
                callable,
            )
        });
        let index_binding = self.declare_hidden_binding(
            "<array callback step>",
            l::ValueType::Data(Type::I32),
            i32_constant(0),
        );
        let bound_binding = self.declare_hidden_binding(
            "<array callback bound>",
            l::ValueType::Data(Type::I32),
            bound,
        );
        let result_binding = initial_result.map(|value| {
            self.declare_hidden_binding(
                "<array callback result>",
                l::ValueType::Data(expr.ty.clone()),
                value,
            )
        });
        // compiler.md §373 rule 6: the result array of a counted `map` is
        // in scope until the normal exit, so an exit by an exception
        // releases it and each handle in it.
        let counted_output = operation == hir::ArrFn::Map
            && is_async_owner_type(&l::ValueType::Data(expr.ty.clone()));
        if let (true, Some(binding), Some(scope)) =
            (counted_output, result_binding, self.scopes.last_mut())
        {
            scope.insert("<array callback result>".to_string(), binding);
        }
        // compiler.md §359 rule 7: the count of the kept elements.
        let kept_binding = in_place.then(|| {
            self.declare_hidden_binding(
                "<array callback kept>",
                l::ValueType::Data(Type::I32),
                i32_constant(0),
            )
        });
        let mut traversal = vec![index_binding, bound_binding];
        traversal.extend(kept_binding);
        traversal.extend(cursor_binding);
        traversal.extend(reverse_index_binding);
        traversal.extend(callable_binding);
        traversal.extend(result_binding);
        traversal.extend(fixed_subject.iter().flat_map(FixedSubject::kept_bindings));

        let header = self.new_state_block(
            Vec::new(),
            Some("array-callback.cond".to_string()),
            &traversal,
        );
        let body = self.new_block(Vec::new(), Some("array-callback.body".to_string()));
        let step = self.new_state_block(
            Vec::new(),
            Some("array-callback.step".to_string()),
            &traversal,
        );
        let exit_forced = result_binding
            .into_iter()
            .chain(kept_binding)
            .collect::<Vec<_>>();
        let exit = self.new_state_block(
            Vec::new(),
            Some("array-callback.exit".to_string()),
            &exit_forced,
        );
        let edge = self.block_target(header, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), &expr.pos)?;

        self.enter_block(header)?;
        let more =
            self.traversal_has_next(cursor_binding, index_binding, bound_binding, &expr.pos)?;
        let exit_target = self.block_target(exit, Vec::new())?;
        self.terminate(
            l::Terminator::ConditionalBranch {
                condition: more,
                then_target: target(body, Vec::new()),
                else_target: exit_target,
            },
            &expr.pos,
        )?;

        self.current = Some(body);
        let step_index = self.read_binding(index_binding, &expr.pos)?;
        let captured_bound = self.read_binding(bound_binding, &expr.pos)?;
        let fixed_index = match (&fixed_subject, reverse) {
            (Some(_), true) => {
                Some(self.reverse_fixed_index(&step_index, &captured_bound, expr)?)
            }
            (Some(_), false) => Some(step_index.clone()),
            (None, _) => None,
        };
        let value = match (&fixed_subject, &fixed_index, cursor_binding) {
            (Some(fixed), Some(index), _) => {
                self.fixed_element(fixed, index.clone(), &element, &expr.pos)?
            }
            (_, _, Some(cursor_binding)) => {
                let cursor = self.read_binding(cursor_binding, &expr.pos)?;
                self.emit(
                    l::InstructionKind::IteratorValue,
                    vec![cursor, step_index.clone(), captured_bound.clone()],
                    Some(l::ValueType::Data(element.clone())),
                    false,
                    Vec::new(),
                    expr.pos.clone(),
                )?
                .expect("static callback iterator value")
            }
            _ => return Err(self.error(&expr.pos, "a traversal has no cursor")),
        };
        let callback_index = if let Some(index) = fixed_index {
            index
        } else if let Some(binding) = reverse_index_binding {
            let reverse_cursor = self.read_binding(binding, &expr.pos)?;
            self.emit(
                l::InstructionKind::IteratorValue,
                vec![reverse_cursor, step_index.clone(), captured_bound.clone()],
                Some(l::ValueType::Data(Type::I32)),
                false,
                Vec::new(),
                expr.pos.clone(),
            )?
            .expect("reverse callback index")
        } else {
            step_index.clone()
        };
        let mut arguments = if matches!(operation, hir::ArrFn::Reduce | hir::ArrFn::ReduceRight) {
            vec![
                self.read_binding(result_binding.expect("reduce result binding"), &expr.pos)?,
                value.clone(),
            ]
        } else {
            vec![value.clone()]
        };
        if indexed {
            arguments.push(callback_index.clone());
        }
        let callable = callable_binding
            .map(|binding| self.read_binding(binding, &expr.pos))
            .transpose()?;
        let callback_result =
            self.emit_static_callback_call(&callback, callable, arguments, call_traps, &expr.pos)?;

        let mut branch_to_step = true;
        match operation {
            hir::ArrFn::Map => {
                let output =
                    self.read_binding(result_binding.expect("map result binding"), &expr.pos)?;
                self.emit_static_array_push(
                    output,
                    callback_result.expect("map callback result"),
                    &expr.pos,
                )?;
            }
            hir::ArrFn::Filter => {
                let push = self.new_block(Vec::new(), Some("array-callback.push".to_string()));
                let step_target = self.block_target(step, Vec::new())?;
                self.terminate(
                    l::Terminator::ConditionalBranch {
                        condition: callback_result.expect("filter callback result"),
                        then_target: target(push, Vec::new()),
                        else_target: step_target,
                    },
                    &expr.pos,
                )?;
                self.current = Some(push);
                let output =
                    self.read_binding(result_binding.expect("filter result binding"), &expr.pos)?;
                if let Some(kept_binding) = kept_binding {
                    self.emit_kept_store(output, kept_binding, value, &expr.pos)?;
                } else {
                    self.emit_static_array_push(output, value, &expr.pos)?;
                }
            }
            hir::ArrFn::Reduce | hir::ArrFn::ReduceRight => {
                self.bindings[result_binding.expect("reduce result binding").0].value =
                    Some(callback_result.expect("reduce callback result"));
            }
            hir::ArrFn::ForEach => {}
            hir::ArrFn::Some | hir::ArrFn::Every | hir::ArrFn::FindIndex => {
                let matched = callback_result.expect("predicate callback result");
                let (finish_on_true, finished_value) = match operation {
                    hir::ArrFn::Some => (true, bool_constant(true)),
                    hir::ArrFn::Every => (false, bool_constant(false)),
                    hir::ArrFn::FindIndex => (true, callback_index),
                    _ => unreachable!(),
                };
                let finish = self.new_block(Vec::new(), Some("array-callback.finish".to_string()));
                let step_target = self.block_target(step, Vec::new())?;
                let (then_target, else_target) = if finish_on_true {
                    (target(finish, Vec::new()), step_target)
                } else {
                    (step_target, target(finish, Vec::new()))
                };
                self.terminate(
                    l::Terminator::ConditionalBranch {
                        condition: matched,
                        then_target,
                        else_target,
                    },
                    &expr.pos,
                )?;
                self.current = Some(finish);
                self.bindings[result_binding.expect("predicate result binding").0].value =
                    Some(finished_value);
                let exit_target = self.block_target(exit, Vec::new())?;
                self.terminate(l::Terminator::Branch(exit_target), &expr.pos)?;
                branch_to_step = false;
            }
            _ => unreachable!(),
        }
        if branch_to_step {
            let edge = self.block_target(step, Vec::new())?;
            self.terminate(l::Terminator::Branch(edge), &expr.pos)?;
        }

        self.enter_block(step)?;
        let index = self.read_binding(index_binding, &expr.pos)?;
        let captured_bound = self.read_binding(bound_binding, &expr.pos)?;
        if let Some(cursor_binding) = cursor_binding {
            let cursor = self.read_binding(cursor_binding, &expr.pos)?;
            let iterator_type = self.bindings[cursor_binding.0].ty.clone();
            let advanced = self
                .emit(
                    l::InstructionKind::IteratorAdvance,
                    vec![cursor, index.clone(), captured_bound.clone()],
                    Some(iterator_type),
                    false,
                    Vec::new(),
                    expr.pos.clone(),
                )?
                .expect("advanced static callback iterator");
            if reverse {
                self.bindings[cursor_binding.0].value = Some(advanced);
            }
        }
        if let Some(binding) = reverse_index_binding {
            let cursor = self.read_binding(binding, &expr.pos)?;
            let iterator_type = self.bindings[binding.0].ty.clone();
            let advanced = self
                .emit(
                    l::InstructionKind::IteratorAdvance,
                    vec![cursor, index.clone(), captured_bound],
                    Some(iterator_type),
                    false,
                    Vec::new(),
                    expr.pos.clone(),
                )?
                .expect("advanced reverse index iterator");
            self.bindings[binding.0].value = Some(advanced);
        }
        let next_index = self
            .emit(
                l::InstructionKind::Binary(l::BinaryOp::Add),
                vec![index, i32_constant(1)],
                Some(l::ValueType::Data(Type::I32)),
                false,
                Vec::new(),
                expr.pos.clone(),
            )?
            .expect("advanced static callback step");
        self.bindings[index_binding.0].value = Some(next_index);
        let edge = self.block_target(header, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), &expr.pos)?;

        self.enter_block(exit)?;
        if let Some(fixed) = &fixed_subject {
            self.finish_fixed_subject(fixed, &expr.pos)?;
        }
        if let (Some(kept_binding), Some(result_binding)) = (kept_binding, result_binding) {
            let output = self.read_binding(result_binding, &expr.pos)?;
            self.emit_kept_end(output, kept_binding, &expr.pos)?;
        }
        let result = result_binding
            .map(|binding| self.read_binding(binding, &expr.pos))
            .transpose()?;
        // compiler.md §373 rule 5: at the normal exit the result array
        // leaves its hidden holder, and its count moves to the consumer.
        if counted_output {
            if let Some(scope) = self.scopes.last_mut() {
                scope.remove("<array callback result>");
            }
            if let Some(l::Operand::Value(id)) = &result {
                self.values[id.0 as usize].fresh_owner = true;
            }
        }
        self.exit_actions(self.scopes.len() - 1, self.usings.len(), &expr.pos)?;
        self.scopes.pop();
        Ok(result)
    }

    /// Lowers `new Set<K>(source)` as one instruction over the
    /// array-literal spread traversal (compiler.md §103.1 rule 4). The
    /// runtime walks the source's own storage behind a shared sink, so
    /// no iterator object and no synthesized call exist on any tier.
    pub(super) fn lower_set_from_source(
        &mut self,
        args: &[hir::Expr],
        expr: &hir::Expr,
    ) -> Result<Option<l::Operand>, LowerError> {
        let [source] = args else {
            return Err(self.error(&expr.pos, "`new Set(source)` takes one source operand"));
        };
        if !matches!(&expr.ty, Type::Set(_)) {
            return Err(self.error(&expr.pos, "`new Set(source)` result is not a Set"));
        }
        let Some((traversal, _)) = source.ty.iteration_element() else {
            return Err(self.error(&source.pos, "`new Set(source)` source is not a container"));
        };
        let spread = convert_spread(hir::SpreadKind::from(traversal));
        let source_value = self.require_expr(source)?;
        let traps = convert_traps(
            &expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload),
        );
        self.emit(
            l::InstructionKind::SetFromSource(spread),
            vec![source_value],
            Some(l::ValueType::Data(expr.ty.clone())),
            false,
            traps,
            expr.pos.clone(),
        )
    }

    pub(super) fn lower_for_each(
        &mut self,
        callee: &hir::Callee,
        args: &[hir::Expr],
        expr: &hir::Expr,
    ) -> Result<Option<l::Operand>, LowerError> {
        let [subject, callback] = args else {
            return Err(self.error(
                &expr.pos,
                format!("forEach lowering expected 2 operands, got {}", args.len()),
            ));
        };
        let expression_traps = convert_traps(
            &expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload),
        );
        let subject_value = self.require_expr(subject)?;
        let callback_value = self.require_expr(callback)?;
        let Type::Func(callback_type) = &callback.ty else {
            return Err(self.error(&callback.pos, "forEach callback is not function-typed"));
        };
        if callback_type.ret != Type::Void {
            return Err(self.error(&callback.pos, "forEach callback does not return void"));
        }

        let (kind, element, secondary, bound) = match (callee, &subject.ty) {
            (hir::Callee::Map(hir::MapFn::ForEach), Type::Map(key, value)) => (
                l::ForOfKind::MapValues,
                (**value).clone(),
                Some((l::ForOfKind::MapKeys, (**key).clone())),
                l::IteratorBoundKind::Live,
            ),
            (hir::Callee::Set(hir::SetFn::ForEach), Type::Set(key)) => (
                l::ForOfKind::SetValues,
                (**key).clone(),
                None,
                l::IteratorBoundKind::Live,
            ),
            _ => {
                return Err(self.error(&subject.pos, "forEach spelling and receiver type disagree"));
            }
        };

        let (iterator_type, iterator) = self.create_iterator(
            subject_value.clone(),
            kind,
            element.clone(),
            bound,
            &expr.pos,
            expression_traps
                .clone()
                .into_iter()
                .filter(|trap| matches!(trap.kind, l::TrapKind::DevOnlyLifetime(0)))
                .collect(),
        )?;
        let secondary_iterator = secondary
            .map(|(kind, element)| {
                self.create_iterator(
                    subject_value.clone(),
                    kind,
                    element,
                    bound,
                    &expr.pos,
                    convert_traps(&subject.statement_read_sites(self.lowering.hir)),
                )
            })
            .transpose()?;
        let captured_bound = self
            .emit(
                l::InstructionKind::IteratorBound,
                vec![iterator.clone()],
                Some(l::ValueType::Data(Type::I32)),
                false,
                Vec::new(),
                expr.pos.clone(),
            )?
            .expect("iterator bound");
        let index = l::Operand::Constant(l::Constant {
            ty: Type::I32,
            kind: l::ConstantKind::Integer(0),
        });

        self.scopes.push(HashMap::new());
        let cursor_binding =
            self.declare_hidden_binding("<for-each cursor>", iterator_type.clone(), iterator);
        let secondary_binding = secondary_iterator.map(|(ty, iterator)| {
            self.declare_hidden_binding("<for-each secondary cursor>", ty, iterator)
        });
        let callback_binding = self.declare_hidden_binding(
            "<for-each callback>",
            l::ValueType::Data(callback.ty.clone()),
            callback_value,
        );
        let index_binding =
            self.declare_hidden_binding("<for-each index>", l::ValueType::Data(Type::I32), index);
        let bound_binding = self.declare_hidden_binding(
            "<for-each bound>",
            l::ValueType::Data(Type::I32),
            captured_bound,
        );
        let mut traversal = vec![
            cursor_binding,
            callback_binding,
            index_binding,
            bound_binding,
        ];
        traversal.extend(secondary_binding);

        let header =
            self.new_state_block(Vec::new(), Some("for-each.cond".to_string()), &traversal);
        let body = self.new_block(Vec::new(), Some("for-each.body".to_string()));
        let step = self.new_state_block(Vec::new(), Some("for-each.step".to_string()), &traversal);
        let exit = self.new_state_block(Vec::new(), Some("for-each.exit".to_string()), &[]);
        let edge = self.block_target(header, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), &expr.pos)?;

        self.enter_block(header)?;
        let cursor = self.read_binding(cursor_binding, &expr.pos)?;
        let index = self.read_binding(index_binding, &expr.pos)?;
        let captured_bound = self.read_binding(bound_binding, &expr.pos)?;
        let more = self
            .emit(
                l::InstructionKind::IteratorHasNext,
                vec![cursor, index, captured_bound],
                Some(l::ValueType::Data(Type::Bool)),
                false,
                Vec::new(),
                expr.pos.clone(),
            )?
            .expect("iterator condition");
        let exit_target = self.block_target(exit, Vec::new())?;
        self.terminate(
            l::Terminator::ConditionalBranch {
                condition: more,
                then_target: target(body, Vec::new()),
                else_target: exit_target,
            },
            &expr.pos,
        )?;

        self.current = Some(body);
        let cursor = self.read_binding(cursor_binding, &expr.pos)?;
        let index = self.read_binding(index_binding, &expr.pos)?;
        let captured_bound = self.read_binding(bound_binding, &expr.pos)?;
        let value = self
            .emit(
                l::InstructionKind::IteratorValue,
                vec![cursor, index.clone(), captured_bound.clone()],
                Some(l::ValueType::Data(element)),
                false,
                Vec::new(),
                expr.pos.clone(),
            )?
            .ok_or_else(|| self.error(&expr.pos, "iterator value produced no value"))?;
        let mut call_operands = vec![self.read_binding(callback_binding, &expr.pos)?, value];
        if let Some(secondary_binding) = secondary_binding {
            let secondary_cursor = self.read_binding(secondary_binding, &expr.pos)?;
            let secondary_type = self.bindings[secondary_binding.0].ty.clone();
            let l::ValueType::Iterator(secondary_type) = secondary_type else {
                unreachable!("secondary cursor binding has an iterator type")
            };
            let secondary_value = self
                .emit(
                    l::InstructionKind::IteratorValue,
                    vec![secondary_cursor, index.clone(), captured_bound],
                    Some(l::ValueType::Data(secondary_type.element)),
                    false,
                    Vec::new(),
                    expr.pos.clone(),
                )?
                .expect("secondary iterator value");
            call_operands.push(secondary_value);
        } else if callback_type.params.len() == 2 {
            call_operands.push(index.clone());
        }
        self.emit(
            l::InstructionKind::Call(l::CallTarget {
                position: l::CallPosition::None,
                kind: l::CallTargetKind::Indirect,
                parameter_types: std::iter::once(l::ValueType::Data(callback.ty.clone()))
                    .chain(callback_type.params.iter().cloned().map(l::ValueType::Data))
                    .collect(),
                return_type: None,
            }),
            call_operands,
            None,
            true,
            expression_traps
                .clone()
                .into_iter()
                .filter(|trap| !matches!(trap.kind, l::TrapKind::DevOnlyLifetime(_)))
                .collect(),
            expr.pos.clone(),
        )?;
        let edge = self.block_target(step, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), &expr.pos)?;

        self.enter_block(step)?;
        let cursor = self.read_binding(cursor_binding, &expr.pos)?;
        let index = self.read_binding(index_binding, &expr.pos)?;
        let captured_bound = self.read_binding(bound_binding, &expr.pos)?;
        let advanced = self
            .emit(
                l::InstructionKind::IteratorAdvance,
                vec![cursor, index.clone(), captured_bound.clone()],
                Some(iterator_type),
                false,
                Vec::new(),
                expr.pos.clone(),
            )?
            .expect("advanced iterator");
        self.bindings[cursor_binding.0].value = Some(advanced);
        if let Some(secondary_binding) = secondary_binding {
            let cursor = self.read_binding(secondary_binding, &expr.pos)?;
            let iterator_type = self.bindings[secondary_binding.0].ty.clone();
            let advanced = self
                .emit(
                    l::InstructionKind::IteratorAdvance,
                    vec![cursor, index.clone(), captured_bound],
                    Some(iterator_type),
                    false,
                    Vec::new(),
                    expr.pos.clone(),
                )?
                .expect("advanced secondary iterator");
            self.bindings[secondary_binding.0].value = Some(advanced);
        }
        let next_index = self
            .emit(
                l::InstructionKind::Binary(l::BinaryOp::Add),
                vec![
                    index,
                    l::Operand::Constant(l::Constant {
                        ty: Type::I32,
                        kind: l::ConstantKind::Integer(1),
                    }),
                ],
                Some(l::ValueType::Data(Type::I32)),
                false,
                Vec::new(),
                expr.pos.clone(),
            )?
            .expect("advanced iterator index");
        self.bindings[index_binding.0].value = Some(next_index);
        let edge = self.block_target(header, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), &expr.pos)?;

        self.enter_block(exit)?;
        self.exit_actions(self.scopes.len() - 1, self.usings.len(), &expr.pos)?;
        self.scopes.pop();
        Ok(None)
    }

    fn lower_switch(
        &mut self,
        disc: &hir::Expr,
        cases: &[hir::SwitchCase],
        pos: &Pos,
    ) -> Result<(), LowerError> {
        let value = self.require_expr(disc)?;
        let exit = self.new_state_block(Vec::new(), Some("switch.exit".to_string()), &[]);
        let has_case_test = cases.iter().any(|case| case.test.is_some());
        let exhaustive_alias =
            matches!(disc.ty, Type::StringAlias(_)) && cases.iter().all(|case| case.test.is_some());
        let no_match = if exhaustive_alias {
            let block = self.new_block(Vec::new(), Some("switch.exhaustive".to_string()));
            self.blocks[block.0 as usize].terminator =
                Some(l::Terminator::Unreachable { pos: pos.clone() });
            block
        } else {
            exit
        };
        let case_blocks = cases
            .iter()
            .enumerate()
            .map(|(index, _)| {
                self.new_state_block(Vec::new(), Some(format!("switch.case.{index}")), &[])
            })
            .collect::<Vec<_>>();
        let mut default = no_match;
        for (case, block) in cases.iter().zip(&case_blocks) {
            if case.test.is_none() {
                default = *block;
            }
        }
        let all_constant = cases
            .iter()
            .filter_map(|case| case.test.as_ref())
            .all(|test| constant_expr(test).is_some());
        if !has_case_test {
            let edge = self.block_target(default, Vec::new())?;
            self.terminate(l::Terminator::Branch(edge), pos)?;
        } else if all_constant {
            let arms = cases
                .iter()
                .zip(&case_blocks)
                .filter_map(|(case, block)| {
                    case.test.as_ref().map(|test| {
                        Ok(l::SwitchArm {
                            value: constant_expr(test).expect("constant switch case"),
                            target: self.block_target(*block, Vec::new())?,
                        })
                    })
                })
                .collect::<Result<Vec<_>, LowerError>>()?;
            let default = self.block_target(default, Vec::new())?;
            self.terminate(
                l::Terminator::Switch {
                    value,
                    arms,
                    default,
                },
                pos,
            )?;
        } else {
            let tests = cases
                .iter()
                .enumerate()
                .filter_map(|(index, case)| case.test.as_ref().map(|test| (index, test)))
                .collect::<Vec<_>>();
            for (test_index, (case_index, test)) in tests.iter().enumerate() {
                let test_value = self.require_expr(test)?;
                let test_value = self.coerce_operand(
                    test_value,
                    l::ValueType::Data(disc.ty.clone()),
                    &test.pos,
                )?;
                let equal = self
                    .emit(
                        l::InstructionKind::Binary(l::BinaryOp::Eq),
                        vec![value.clone(), test_value],
                        Some(l::ValueType::Data(Type::Bool)),
                        false,
                        Vec::new(),
                        test.pos.clone(),
                    )?
                    .expect("switch test result");
                let miss = if test_index + 1 == tests.len() {
                    default
                } else {
                    self.new_state_block(
                        Vec::new(),
                        Some(format!("switch.test.{}", test_index + 1)),
                        &[],
                    )
                };
                let then_target = self.block_target(case_blocks[*case_index], Vec::new())?;
                let else_target = self.block_target(miss, Vec::new())?;
                self.terminate(
                    l::Terminator::ConditionalBranch {
                        condition: equal,
                        then_target,
                        else_target,
                    },
                    &test.pos,
                )?;
                if test_index + 1 != tests.len() {
                    self.enter_block(miss)?;
                }
            }
        }
        self.controls.push(self.control(exit, None));
        let mut previous_end = None;
        for (index, (case, block)) in cases.iter().zip(&case_blocks).enumerate() {
            if let Some(end) = previous_end {
                self.current = Some(end);
                let edge = self.block_target(*block, Vec::new())?;
                self.terminate(l::Terminator::Branch(edge), &case.pos)?;
            }
            self.enter_block(*block)?;
            self.lower_scoped(&case.body)?;
            previous_end = self.current;
            if index + 1 == cases.len() {
                if let Some(end) = previous_end.take() {
                    self.current = Some(end);
                    let edge = self.block_target(exit, Vec::new())?;
                    self.terminate(l::Terminator::Branch(edge), &case.pos)?;
                }
            }
        }
        self.controls.pop();
        let exit_reachable = self.block_reachable(exit);
        if exit_reachable {
            self.enter_block(exit)?;
        } else {
            self.current = None;
        }
        Ok(())
    }
}
