//! The other-effect fact of compiler.md §444 rule 3a.
use super::*;

pub(super) enum RootClass {
    This,
    OwnValue,
    Outside,
}

impl Graph<'_> {
    // §444 rules 1 and 3a share the path through value storage.
    pub(super) fn place_root<'b>(&self, mut target: &'b Expr) -> Option<&'b Expr> {
        loop {
            if let ExprKind::Field { obj, name } = &target.kind {
                if let Type::Class(class) = obj.ty {
                    if self
                        .module
                        .classes
                        .get(class.0)
                        .and_then(|c| c.fields.iter().find(|f| f.name == *name))
                        .is_some_and(|f| matches!(f.ty, Type::Nullable(..)))
                    {
                        return None;
                    }
                }
            }
            match &target.kind {
                ExprKind::This | ExprKind::Local(..) => return Some(target),
                ExprKind::Cast(inner) if self.value_storage(&inner.ty) => target = inner,
                ExprKind::Field { obj, .. } | ExprKind::Index { obj, .. }
                    if self.value_storage(&obj.ty) =>
                {
                    target = obj
                }
                _ => return None,
            }
        }
    }

    pub(super) fn root_class(&self, unit: usize, target: &Expr) -> RootClass {
        let Some(root) = self.place_root(target) else {
            return RootClass::Outside;
        };
        if matches!(&root.kind, ExprKind::This)
            || matches!(&root.kind, ExprKind::Local(name, ..) if name == "this")
        {
            return RootClass::This;
        }
        let ExprKind::Local(name, ..) = &root.kind else {
            return RootClass::Outside;
        };
        // §444 rule 3a: captured locals have no declaration in this unit.
        if self.locals.get(&(unit, name.clone())).is_some_and(|types| {
            types.iter().all(|ty| {
                self.is_value_class(ty)
                    || matches!(
                        ty,
                        Type::FixedArray(..)
                            | Type::I8
                            | Type::U8
                            | Type::I16
                            | Type::U16
                            | Type::I32
                            | Type::U32
                            | Type::I64
                            | Type::U64
                            | Type::F16
                            | Type::F32
                            | Type::F64
                            | Type::Bool
                            | Type::Str
                            | Type::Enum(_)
                            | Type::StringAlias(_)
                            | Type::Date
                    )
            })
        }) {
            RootClass::OwnValue
        } else {
            RootClass::Outside
        }
    }

    fn local_store(&self, unit: usize, target: &Expr) -> bool {
        matches!(self.root_class(unit, target), RootClass::OwnValue)
    }

    pub(super) fn other_effects(&self, writes: &[Option<&Pos>]) -> Vec<bool> {
        let mut effects = vec![false; self.callers.len()];
        for &(unit, statement) in &self.statements {
            effects[unit] |= !matches!(
                statement,
                Stmt::Let { .. }
                    | Stmt::Expr(_)
                    | Stmt::Return { .. }
                    | Stmt::If { .. }
                    | Stmt::While { .. }
                    | Stmt::DoWhile { .. }
                    | Stmt::For { .. }
                    | Stmt::ForOf { .. }
                    | Stmt::Switch { .. }
                    | Stmt::Break(_)
                    | Stmt::Continue(_)
                    | Stmt::Block(_)
                    | Stmt::Try { .. }
                    | Stmt::Using { .. }
            );
        }
        for &(unit, expression) in &self.expressions {
            effects[unit] |= match &expression.kind {
                ExprKind::Assign { target, .. } => {
                    !self.starts_at_this(target) && !self.local_store(unit, target)
                }
                ExprKind::Call { callee, .. } => match callee {
                    Callee::Func(symbol) => self.function(symbol).is_none(),
                    Callee::LambdaSelf { .. } => false,
                    Callee::Value(value) | Callee::NamedLambda { value, .. } => {
                        !matches!(&value.kind, ExprKind::Local(name, ..)
                            if self.local_lambdas.contains(&(unit, name.clone())))
                    }
                    Callee::Method { recv, name } => match recv.ty {
                        Type::Class(class) => self.method(class, name).is_none_or(|callee| {
                            writes[callee].is_some()
                                && !self.starts_at_this(recv)
                                && !self.local_store(unit, recv)
                        }),
                        _ => true,
                    },
                    Callee::Math(function) => *function == hir::MathFn::Random,
                    _ => true,
                },
                ExprKind::Int(_)
                | ExprKind::Float(_)
                | ExprKind::Bool(_)
                | ExprKind::Str(_)
                | ExprKind::Null
                | ExprKind::This
                | ExprKind::Local(..)
                | ExprKind::Global(..)
                | ExprKind::EnumMember { .. }
                | ExprKind::Unary { .. }
                | ExprKind::Binary { .. }
                | ExprKind::AbsenceTest { .. }
                | ExprKind::BoxValue(_)
                | ExprKind::Cast(_)
                | ExprKind::Unassigned
                | ExprKind::Zero
                | ExprKind::RawNew { .. }
                | ExprKind::Field { .. }
                | ExprKind::Length(_)
                | ExprKind::Index { .. }
                | ExprKind::ArrayLit(_)
                | ExprKind::ArraySpreadLit(_)
                | ExprKind::Template(_)
                | ExprKind::Cond { .. }
                | ExprKind::Prefix { .. }
                | ExprKind::Seq { .. }
                | ExprKind::Lambda { .. }
                | ExprKind::FuncRef(_)
                | ExprKind::LambdaMember(_)
                | ExprKind::New { .. }
                | ExprKind::DescriptorLit { .. } => false,
                // Unknown forms accept the call, as §444 rule 3a requires.
                _ => true,
            };
        }
        let declarations: HashSet<_> = self.lambda_parents.iter().copied().collect();
        let mut queue: VecDeque<_> = effects
            .iter()
            .enumerate()
            .filter_map(|(i, effect)| effect.then_some(i))
            .collect();
        while let Some(unit) = queue.pop_front() {
            for &caller in &self.callers[unit] {
                // §444 rule 3a: a lambda declaration does not call its body.
                if declarations.contains(&(unit, caller)) {
                    continue;
                }
                if !effects[caller] {
                    effects[caller] = true;
                    queue.push_back(caller);
                }
            }
        }
        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suspension_units_match_the_hand_written_list() {
        let module = crate::check_program(&[crate::SourceFile::new(
            "main.ts",
            "
function* yielded(): Generator<i32> { yield 1; }
async function plain(): Promise<i32> { return 1; }
async function awaited(): Promise<i32> { return await plain(); }
export function main(): void {}",
        )])
        .expect("suspension forms");
        let mut graph = Graph::new(&module);
        graph.walk_program();
        let effects = graph.other_effects(&vec![None; graph.callers.len()]);
        for (name, effect) in [
            ("yielded", true),
            ("plain", false),
            ("awaited", true),
            ("main", false),
        ] {
            let function = module
                .functions
                .iter()
                .find(|f| f.name == name)
                .expect("unit");
            let unit = graph.function(&function.symbol).expect("graph unit");
            assert_eq!(effects[unit], effect, "{name}");
        }
    }
}
