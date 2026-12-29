//! Collects initializer HIR effects under compiler.md §137 rules 5, 5a, and 5b.

use super::*;

impl<'a> ModuleEffectScanner<'a> {
    pub(super) fn new(classes: &'a [hir::ClassDef]) -> Self {
        Self {
            owners: None,
            classes,
            methods: std::rc::Rc::new(
                classes
                    .iter()
                    .enumerate()
                    .flat_map(|(id, class)| {
                        class
                            .methods
                            .iter()
                            .map(move |method| (ClassId(id), method.symbol.clone()))
                    })
                    .collect(),
            ),
            generators: None,
            defaults: None,
            ambiguous_class_names: None,
            effects: ModuleEffects::default(),
            lambda_name: "[lambda]".to_string(),
            diagnosed_accesses: &[],
            locals: HashMap::new(),
        }
    }

    pub(super) fn with_diagnosed_accesses(mut self, positions: &'a [Pos]) -> Self {
        self.diagnosed_accesses = positions;
        self
    }

    pub(super) fn with_lambda_name(mut self, name: &str) -> Self {
        self.lambda_name = name.to_string();
        self
    }

    pub(super) fn fresh(&self) -> Self {
        Self {
            owners: self.owners,
            classes: self.classes,
            methods: self.methods.clone(),
            generators: self.generators,
            defaults: self.defaults,
            ambiguous_class_names: self.ambiguous_class_names,
            effects: ModuleEffects::default(),
            lambda_name: "[lambda]".to_string(),
            diagnosed_accesses: &[],
            locals: HashMap::new(),
        }
    }
    fn nested(&self) -> Self {
        let mut scanner = self.fresh();
        scanner.lambda_name = self.lambda_name.clone();
        scanner.locals = self.locals.clone();
        scanner
    }

    // compiler.md §288 rule 3a: each evaluated lambda default has a declaration-style route.
    fn lambda_defaults(&mut self, callee: &hir::Callee, supplied: usize) {
        let Some(defaults) = callee.lambda_defaults() else {
            return;
        };
        let owner = match callee {
            hir::Callee::NamedLambda { value, .. } => match &value.kind {
                hir::ExprKind::Global(name, _) => source_name(name.full_text()),
                hir::ExprKind::Local(name, ..) => name.clone(),
                _ => self.lambda_name.clone(),
            },
            _ => self.lambda_name.clone(),
        };
        let Some(hir::Expr {
            kind: hir::ExprKind::Lambda { params, .. },
            ..
        }) = self
            .owners
            .and_then(|owners| owners.get(&defaults.id))
            .copied()
        else {
            return;
        };
        for (index, parameter) in params.iter().enumerate().skip(supplied) {
            let Some(_) = &parameter.default else {
                continue;
            };
            let unit =
                ModuleFunction::Default(Box::new(ModuleFunction::Lambda(defaults.id)), index);
            self.record_call(unit, format!("{owner} (default of {})", parameter.name));
        }
    }

    pub(super) fn with_generators(mut self, generators: &'a HashSet<ModuleFunction>) -> Self {
        self.generators = Some(generators);
        self
    }

    pub(super) fn function(self, function: &hir::Function) -> ModuleEffects {
        self.function_unit(function, ModuleFunction::Free(function.symbol.clone()))
    }

    pub(super) fn function_unit(
        mut self,
        function: &hir::Function,
        unit: ModuleFunction,
    ) -> ModuleEffects {
        self.parameters(unit, &function.params);
        self.stmts(&function.body);
        self.effects
    }

    pub(super) fn constructor(mut self, class: &hir::ClassDef, id: ClassId) -> ModuleEffects {
        if let Some(constructor) = &class.ctor {
            self.parameters(ModuleFunction::Constructor(id), &constructor.params);
        }
        for field in &class.fields {
            if let Some(initializer) = &field.init {
                self.expr(initializer);
            }
        }
        if let Some(constructor) = &class.ctor {
            self.stmts(&constructor.body);
        }
        self.effects
    }

    pub(super) fn with_defaults(
        mut self,
        defaults: &'a HashMap<ModuleFunction, Vec<(usize, String)>>,
    ) -> Self {
        self.defaults = Some(defaults);
        self
    }

    pub(super) fn with_class_labels(mut self, names: &'a HashSet<&'a str>) -> Self {
        self.ambiguous_class_names = Some(names);
        self
    }

    fn class_member_label(&self, class: &hir::ClassDef, member: &str) -> String {
        let Some(names) = self.ambiguous_class_names else {
            return identity::class_member_label(self.classes, class, member);
        };
        hir::declaration_label(
            &format!("{}.{}", class.name, source_name(member)),
            &class.pos,
            names.contains(class.name.as_str()),
        )
    }

    fn call_defaults(&mut self, unit: ModuleFunction, supplied: usize) {
        let defaults = self.defaults.and_then(|defaults| defaults.get(&unit));
        for (index, label) in defaults.into_iter().flatten() {
            if *index >= supplied {
                self.record_call(
                    ModuleFunction::Default(Box::new(unit.clone()), *index),
                    label.clone(),
                );
            }
        }
    }

    fn record_access(&mut self, name: &str) {
        self.effects.accesses.insert(name.to_string());
    }

    fn record_indirect_call(&mut self) {
        let values = ModuleValues::unknown();
        self.effects.indirect.push(values.clone());
        self.effects
            .call_sources
            .push(ModuleCallSource::Unspecified(values));
    }

    fn record_call(&mut self, function: ModuleFunction, label: String) {
        if self
            .generators
            .is_some_and(|units| units.contains(&function))
        {
            self.effects.made.push(function);
        } else {
            self.effects.calls.push((function, label));
        }
    }

    fn callback(&mut self, args: &[hir::Expr]) {
        use hir::ExprKind as K;
        let Some(argument) = args.get(1) else {
            self.record_indirect_call();
            return;
        };
        let values = self.values(argument);
        self.effects
            .call_sources
            .push(ModuleCallSource::Unspecified(values.clone()));
        match &argument.kind {
            K::Lambda { id, .. } => {
                self.record_call(ModuleFunction::Lambda(*id), "[lambda]".to_string())
            }
            K::FuncRef(name) => self.record_call(
                ModuleFunction::Free(name.clone()),
                name.full_text().to_string(),
            ),
            K::Int(_)
            | K::Float(_)
            | K::Bool(_)
            | K::Str(_)
            | K::Null
            | K::This
            | K::Local(..)
            | K::Global(..)
            | K::LambdaMember(_)
            | K::EnumMember { .. }
            | K::Unary { .. }
            | K::Binary { .. }
            | K::AbsenceTest { .. }
            | K::Assign { .. }
            | K::BoxValue(_)
            | K::Cast(_)
            | K::Call { .. }
            | K::New { .. }
            | K::RawNew { .. }
            | K::DescriptorLit { .. }
            | K::Field { .. }
            | K::Length(_)
            | K::Index { .. }
            | K::ArrayLit(_)
            | K::ArraySpreadLit(_)
            | K::Template(_)
            | K::Yield(_)
            | K::AsyncSuspend
            | K::AsyncHandleAwait(_)
            | K::AsyncCall { .. }
            | K::AsyncHandleCreate { .. }
            | K::AsyncHandleTransfer { .. }
            | K::TaskGroup { .. }
            | K::AsyncAll { .. }
            | K::Cond { .. }
            | K::Prefix { .. }
            | K::Seq { .. }
            | K::Zero
            | K::Unassigned => self.effects.indirect.push(values),
        }
    }

    pub(super) fn class_of(ty: &Type) -> Option<ClassId> {
        match ty {
            Type::Class(id) => Some(*id),
            Type::Nullable(inner, _) => Self::class_of(inner),
            _ => None,
        }
    }

    pub(super) fn method_call(&mut self, receiver: &hir::Expr, name: &hir::Symbol) {
        let Some(class_id) = Self::class_of(&receiver.ty) else {
            self.record_indirect_call();
            return;
        };
        let Some(class) = self.classes.get(class_id.0) else {
            self.record_indirect_call();
            return;
        };
        if self.methods.contains(&(class_id, name.clone())) {
            self.record_call(
                ModuleFunction::Method(class_id, name.clone()),
                self.class_member_label(class, name.full_text()),
            );
        } else {
            self.record_indirect_call();
        }
    }

    fn async_callee(&mut self, callee: &hir::AsyncCallee) {
        match callee {
            hir::AsyncCallee::Function(name) => {
                self.record_call(
                    ModuleFunction::Free(name.clone()),
                    name.full_text().to_owned(),
                );
            }
            hir::AsyncCallee::Method {
                class,
                receiver: _,
                name,
            } => {
                let label = self.classes.get(class.0).map_or_else(
                    || name.full_text().to_owned(),
                    |definition| self.class_member_label(definition, name.full_text()),
                );
                self.record_call(ModuleFunction::Method(*class, name.clone()), label);
            }
        }
    }

    fn stmts(&mut self, statements: &[hir::Stmt]) {
        for statement in statements {
            self.stmt(statement);
        }
    }

    fn scoped_stmts(&mut self, statements: &[hir::Stmt]) {
        let locals = self.locals.clone();
        self.stmts(statements);
        self.locals = locals;
    }

    pub(super) fn stmt(&mut self, statement: &hir::Stmt) {
        use hir::Stmt as S;
        // compiler.md §332 rules 2 and 5: each statement names its use and lexical scope.
        match statement {
            S::Let {
                name,
                init,
                mutable,
                ..
            } => {
                let label = std::mem::replace(&mut self.lambda_name, name.clone());
                self.expr_use(init, *mutable);
                let values = if *mutable {
                    ModuleValues::unknown()
                } else {
                    self.values(init)
                };
                self.locals.insert(name.clone(), values);
                self.lambda_name = label;
            }
            S::Expr(value) | S::Throw { value, .. } => self.expr(value),
            S::Return { value, .. } => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
            S::If {
                cond, then, els, ..
            } => {
                self.expr(cond);
                self.scoped_stmts(then);
                if let Some(els) = els {
                    self.scoped_stmts(els);
                }
            }
            S::While { cond, body, .. } => {
                self.expr(cond);
                self.scoped_stmts(body);
            }
            S::DoWhile { body, cond, .. } => {
                self.scoped_stmts(body);
                self.expr(cond);
            }
            S::For {
                init,
                cond,
                step,
                body,
                ..
            } => {
                let locals = self.locals.clone();
                if let Some(init) = init {
                    self.stmt(init);
                }
                if let Some(cond) = cond {
                    self.expr(cond);
                }
                self.scoped_stmts(step);
                self.scoped_stmts(body);
                self.locals = locals;
            }
            S::ForOf {
                name,
                subject,
                body,
                ..
            }
            | S::GeneratorForOf {
                name,
                subject,
                body,
                ..
            } => {
                self.expr(subject);
                let locals = self.locals.clone();
                self.locals.insert(name.clone(), ModuleValues::unknown());
                self.stmts(body);
                self.locals = locals;
                if matches!(statement, S::GeneratorForOf { .. }) {
                    self.record_indirect_call();
                }
            }
            S::Switch { disc, cases, .. } => {
                self.expr(disc);
                for case in cases {
                    if let Some(test) = &case.test {
                        self.expr(test);
                    }
                    self.scoped_stmts(&case.body);
                }
            }
            S::Block(body) => self.scoped_stmts(body),
            S::Try {
                body,
                binding,
                handler,
                ..
            } => {
                self.scoped_stmts(body);
                let locals = self.locals.clone();
                if let Some((name, _)) = binding {
                    self.locals.insert(name.clone(), ModuleValues::unknown());
                }
                self.stmts(handler);
                self.locals = locals;
            }
            S::Using {
                body,
                finalizer,
                bindings,
                ..
            } => {
                let locals = self.locals.clone();
                self.stmts(body);
                if let Some(finalizer) = finalizer {
                    self.scoped_stmts(finalizer);
                }
                for binding in bindings.iter().rev() {
                    self.stmt(&binding.hook());
                }
                self.locals = locals;
            }
            S::Break(_) | S::Continue(_) => {}
        }
    }

    pub(super) fn callee(&mut self, callee: &hir::Callee, args: &[hir::Expr]) -> bool {
        let mut callback = false;
        use hir::Callee as C;
        match callee {
            C::Func(name) => {
                self.record_call(
                    ModuleFunction::Free(name.clone()),
                    name.full_text().to_owned(),
                );
            }
            C::Standard(_) | C::Foreign(_) => self.record_indirect_call(),
            C::Value(value) | C::NamedLambda { value, .. } => {
                let values = self.values(value);
                self.effects.indirect.push(values.clone());
                self.effects
                    .call_sources
                    .push(ModuleCallSource::Expression(values));
            }
            C::LambdaSelf { id, .. } => {
                let values = ModuleValues::made(ModuleFunction::Lambda(*id));
                self.effects.indirect.push(values.clone());
                self.effects
                    .call_sources
                    .push(ModuleCallSource::Expression(values));
            }
            C::Method { recv, name } => {
                if let Some((hir::OperationSignatureTarget::BuiltinMethod(method), _)) =
                    hir::operation_signature_target(callee)
                {
                    // compiler.md §137 rule 5b: a generator step is indirect.
                    match method {
                        hir::BuiltinMethod::ArrayPush
                        | hir::BuiltinMethod::ArrayPop
                        | hir::BuiltinMethod::ArrayClear
                        | hir::BuiltinMethod::StringSlice => {}
                        hir::BuiltinMethod::GeneratorNext => self.record_indirect_call(),
                    }
                } else {
                    self.method_call(recv, name);
                }
            }
            C::Ambient(function) => {
                if match function {
                    hir::AmbientFn::Print
                    | hir::AmbientFn::Unreachable
                    | hir::AmbientFn::Collect
                    | hir::AmbientFn::UnsafeDelete => false,
                } {
                    self.record_indirect_call();
                }
            }
            C::ContextBytes { function, .. } => {
                if match function {
                    hir::ContextBytesFn::BytesOf
                    | hir::ContextBytesFn::BytesInto
                    | hir::ContextBytesFn::FromBytes => false,
                } {
                    self.record_indirect_call();
                }
            }
            C::Math(function) => {
                if match function {
                    hir::MathFn::Abs
                    | hir::MathFn::Acos
                    | hir::MathFn::Acosh
                    | hir::MathFn::Asin
                    | hir::MathFn::Asinh
                    | hir::MathFn::Atan
                    | hir::MathFn::Atanh
                    | hir::MathFn::Cbrt
                    | hir::MathFn::Ceil
                    | hir::MathFn::Cos
                    | hir::MathFn::Cosh
                    | hir::MathFn::Exp
                    | hir::MathFn::Expm1
                    | hir::MathFn::Floor
                    | hir::MathFn::Log
                    | hir::MathFn::Log1p
                    | hir::MathFn::Log10
                    | hir::MathFn::Log2
                    | hir::MathFn::Round
                    | hir::MathFn::Sign
                    | hir::MathFn::Sin
                    | hir::MathFn::Sinh
                    | hir::MathFn::Sqrt
                    | hir::MathFn::Tan
                    | hir::MathFn::Tanh
                    | hir::MathFn::Trunc
                    | hir::MathFn::Atan2
                    | hir::MathFn::Hypot
                    | hir::MathFn::Pow
                    | hir::MathFn::Max
                    | hir::MathFn::Min
                    | hir::MathFn::Random
                    | hir::MathFn::Clz32
                    | hir::MathFn::Imul
                    | hir::MathFn::Fround
                    | hir::MathFn::F32ToBits
                    | hir::MathFn::F32FromBits => false,
                } {
                    self.record_indirect_call();
                }
            }
            C::Num(function) => {
                if match function {
                    hir::NumFn::IsNaN
                    | hir::NumFn::IsFinite
                    | hir::NumFn::IsInteger
                    | hir::NumFn::IsSafeInteger
                    | hir::NumFn::ParseInt
                    | hir::NumFn::ParseFloat
                    | hir::NumFn::ToFixed
                    | hir::NumFn::ToStringF32
                    | hir::NumFn::ToStringF64
                    | hir::NumFn::ToExponential
                    | hir::NumFn::ToPrecision => false,
                } {
                    self.record_indirect_call();
                }
            }
            C::Date(function) => {
                if match function {
                    hir::DateFn::New
                    | hir::DateFn::Utc
                    | hir::DateFn::Now
                    | hir::DateFn::GetUtcFullYear
                    | hir::DateFn::GetUtcMonth
                    | hir::DateFn::GetUtcDate
                    | hir::DateFn::GetUtcDay
                    | hir::DateFn::GetUtcHours
                    | hir::DateFn::GetUtcMinutes
                    | hir::DateFn::GetUtcSeconds
                    | hir::DateFn::GetUtcMilliseconds
                    | hir::DateFn::ToIso
                    | hir::DateFn::ToUtcString => false,
                } {
                    self.record_indirect_call();
                }
            }
            C::Json(function) => {
                if match function {
                    hir::JsonFn::Begin
                    | hir::JsonFn::BeginTracked
                    | hir::JsonFn::Finish
                    | hir::JsonFn::Raw
                    | hir::JsonFn::Str
                    | hir::JsonFn::I32
                    | hir::JsonFn::U32
                    | hir::JsonFn::I64
                    | hir::JsonFn::U64
                    | hir::JsonFn::F32
                    | hir::JsonFn::F64
                    | hir::JsonFn::Bool
                    | hir::JsonFn::Date
                    | hir::JsonFn::Null
                    | hir::JsonFn::Visit
                    | hir::JsonFn::Leave
                    | hir::JsonFn::ParseBegin
                    | hir::JsonFn::ParseEnd
                    | hir::JsonFn::ParseRoot
                    | hir::JsonFn::ParseIsKind
                    | hir::JsonFn::ParseNumberFits
                    | hir::JsonFn::ParseNumber
                    | hir::JsonFn::ParseInteger
                    | hir::JsonFn::ParseBool
                    | hir::JsonFn::ParseAliasValue
                    | hir::JsonFn::ParseStringEquals
                    | hir::JsonFn::ParseString
                    | hir::JsonFn::ParseArrayLen
                    | hir::JsonFn::ParseArrayGet
                    | hir::JsonFn::ParseObjectGet
                    | hir::JsonFn::ParseRecord
                    | hir::JsonFn::ParseField
                    | hir::JsonFn::ParseIndex
                    | hir::JsonFn::ParseRelabel
                    | hir::JsonFn::ParseMismatch
                    | hir::JsonFn::ParseFailure => false,
                } {
                    self.record_indirect_call();
                }
            }
            C::Text(function) => {
                if match function {
                    hir::TextFn::ErrorToString
                    | hir::TextFn::EncodeUri
                    | hir::TextFn::EncodeComponent
                    | hir::TextFn::DecodeUri
                    | hir::TextFn::DecodeComponent
                    | hir::TextFn::UriFailure
                    | hir::TextFn::ComponentFailure => false,
                } {
                    self.record_indirect_call();
                }
            }
            C::Str(function) => {
                if match function {
                    hir::StrFn::Slice
                    | hir::StrFn::IndexOf
                    | hir::StrFn::LastIndexOf
                    | hir::StrFn::Includes
                    | hir::StrFn::StartsWith
                    | hir::StrFn::EndsWith
                    | hir::StrFn::CharCodeAt
                    | hir::StrFn::Split
                    | hir::StrFn::Trim
                    | hir::StrFn::TrimStart
                    | hir::StrFn::TrimEnd
                    | hir::StrFn::Repeat
                    | hir::StrFn::PadStart
                    | hir::StrFn::PadEnd
                    | hir::StrFn::ToUpperCase
                    | hir::StrFn::ToLowerCase
                    | hir::StrFn::Replace
                    | hir::StrFn::ReplaceAll
                    | hir::StrFn::Substring
                    | hir::StrFn::Substr
                    | hir::StrFn::CharAt
                    | hir::StrFn::CodePointAt
                    | hir::StrFn::Concat
                    | hir::StrFn::At
                    | hir::StrFn::Normalize
                    | hir::StrFn::GraphemeLength
                    | hir::StrFn::SliceGraphemes => false,
                } {
                    self.record_indirect_call();
                }
            }
            C::Regex(function) => {
                if match function {
                    hir::RegexFn::Literal
                    | hir::RegexFn::New
                    | hir::RegexFn::Test
                    | hir::RegexFn::Source
                    | hir::RegexFn::Flags
                    | hir::RegexFn::Search
                    | hir::RegexFn::Replace
                    | hir::RegexFn::ReplaceAll
                    | hir::RegexFn::Split
                    | hir::RegexFn::MatchStart
                    | hir::RegexFn::MatchEnd
                    | hir::RegexFn::Global
                    | hir::RegexFn::IgnoreCase
                    | hir::RegexFn::Multiline
                    | hir::RegexFn::DotAll
                    | hir::RegexFn::Unicode
                    | hir::RegexFn::HasIndices
                    | hir::RegexFn::Sticky
                    | hir::RegexFn::ToString => false,
                } {
                    self.record_indirect_call();
                }
            }
            C::Arr(function) => {
                if match function {
                    hir::ArrFn::ForEach
                    | hir::ArrFn::Map
                    | hir::ArrFn::Filter
                    | hir::ArrFn::Reduce
                    | hir::ArrFn::Some
                    | hir::ArrFn::Every
                    | hir::ArrFn::FindIndex
                    | hir::ArrFn::Sort
                    | hir::ArrFn::ReduceRight
                    | hir::ArrFn::Find
                    | hir::ArrFn::FindLast
                    | hir::ArrFn::FindLastIndex
                    | hir::ArrFn::FlatMap => true,
                    hir::ArrFn::IndexOf
                    | hir::ArrFn::LastIndexOf
                    | hir::ArrFn::Includes
                    | hir::ArrFn::Join
                    | hir::ArrFn::Slice
                    | hir::ArrFn::Fill
                    | hir::ArrFn::Reverse
                    | hir::ArrFn::Concat
                    | hir::ArrFn::Splice
                    | hir::ArrFn::Shift
                    | hir::ArrFn::Unshift
                    | hir::ArrFn::CopyWithin
                    | hir::ArrFn::At => false,
                } {
                    callback = true;
                    self.callback(args);
                }
            }
            C::Map(function) => {
                if match function {
                    hir::MapFn::ForEach | hir::MapFn::GroupBy => true,
                    hir::MapFn::New
                    | hir::MapFn::Size
                    | hir::MapFn::Get
                    | hir::MapFn::GetOr
                    | hir::MapFn::Set
                    | hir::MapFn::Has
                    | hir::MapFn::Delete
                    | hir::MapFn::Clear => false,
                } {
                    callback = true;
                    self.callback(args);
                }
            }
            C::Set(function) => {
                if match function {
                    hir::SetFn::ForEach => true,
                    hir::SetFn::New
                    | hir::SetFn::Size
                    | hir::SetFn::Add
                    | hir::SetFn::Has
                    | hir::SetFn::Delete
                    | hir::SetFn::Clear
                    | hir::SetFn::Union
                    | hir::SetFn::Intersection
                    | hir::SetFn::Difference
                    | hir::SetFn::SymmetricDifference
                    | hir::SetFn::IsSubsetOf
                    | hir::SetFn::IsSupersetOf
                    | hir::SetFn::IsDisjointFrom => false,
                } {
                    callback = true;
                    self.callback(args);
                }
            }
            C::Worker(function) => {
                if match function {
                    hir::WorkerFn::Spawn(..)
                    | hir::WorkerFn::Post
                    | hir::WorkerFn::Poll
                    | hir::WorkerFn::Close
                    | hir::WorkerFn::Join
                    | hir::WorkerFn::InboxWait
                    | hir::WorkerFn::InboxPoll
                    | hir::WorkerFn::OutboxPost
                    | hir::WorkerFn::Receive => false,
                } {
                    self.record_indirect_call();
                }
            }
        }
        callback
    }

    pub(super) fn expr(&mut self, expression: &hir::Expr) {
        self.expr_use(expression, true);
    }

    pub(super) fn expr_use(&mut self, expression: &hir::Expr, escapes: bool) {
        use hir::ExprKind as K;
        if escapes {
            self.effects.escapes.push(self.values(expression));
        }

        match &expression.kind {
            K::LambdaMember(id) => self.effects.made.push(ModuleFunction::Lambda(*id)),
            K::Lambda {
                id, params, body, ..
            } => {
                let unit = ModuleFunction::Lambda(*id);
                let mut scanner = self.nested();
                scanner.parameters(unit.clone(), params);
                // compiler.md §440 rule 5: summarize each default at its owner.
                for (index, parameter) in params.iter().enumerate() {
                    if let Some(value) = &parameter.default {
                        let mut default = scanner.nested();
                        default.expr(value);
                        self.effects
                            .lambdas
                            .extend(std::mem::take(&mut default.effects.lambdas));
                        self.effects.lambdas.insert(
                            ModuleFunction::Default(Box::new(unit.clone()), index),
                            default.effects,
                        );
                    }
                }

                scanner.stmts(body);
                self.effects
                    .lambdas
                    .extend(std::mem::take(&mut scanner.effects.lambdas));
                self.effects.lambdas.insert(unit.clone(), scanner.effects);
                self.effects.made.push(unit);
                return;
            }
            K::DescriptorLit { class, fields } => {
                if let Some(definition) = self.classes.get(class.0) {
                    for (index, field) in fields.iter().enumerate() {
                        if let Some(value) = field.as_ref().or_else(|| {
                            definition
                                .fields
                                .get(index)
                                .and_then(|field| field.init.as_ref())
                        }) {
                            self.expr(value);
                        }
                    }
                } else {
                    for field in fields.iter().flatten() {
                        self.expr(field);
                    }
                    self.record_indirect_call();
                }
                return;
            }
            K::Global(name, _) => {
                // §241 rule 1 owns a direct access diagnosed at this site.
                if !self.diagnosed_accesses.contains(&expression.pos) {
                    self.record_access(name.full_text());
                }
            }
            K::FuncRef(name) => self.effects.made.push(ModuleFunction::Free(name.clone())),
            K::Call { callee, args, .. } => {
                self.lambda_defaults(callee, args.len());
                let unit = match callee {
                    hir::Callee::Func(name) => Some(ModuleFunction::Free(name.clone())),
                    hir::Callee::Method { recv, name } => {
                        Self::class_of(&recv.ty).map(|id| ModuleFunction::Method(id, name.clone()))
                    }
                    _ => None,
                };
                if let Some(unit) = unit {
                    self.call_defaults(unit, args.len());
                }
                let callback = self.callee(callee, args);
                let direct = self.direct_callee(callee);
                self.call_uses(callee, args, direct, callback);
                return;
            }
            K::New { class, args } => {
                self.call_defaults(ModuleFunction::Constructor(*class), args.len());
                let label = self.classes.get(class.0).map_or_else(
                    || "constructor".to_string(),
                    |definition| self.class_member_label(definition, "constructor"),
                );
                let unit = ModuleFunction::Constructor(*class);
                self.record_call(unit.clone(), label);
                // compiler.md §332 rule 2: an implicit field constructor retains each argument.
                let declared = self
                    .classes
                    .get(class.0)
                    .is_some_and(|class| class.ctor.is_some());
                self.argument_uses(args, declared.then_some(unit), false);
                return;
            }
            K::AsyncCall { callee, args } | K::AsyncHandleCreate { callee, args, .. } => {
                let unit = match callee {
                    hir::AsyncCallee::Function(name) => ModuleFunction::Free(name.clone()),
                    hir::AsyncCallee::Method { class, name, .. } => {
                        ModuleFunction::Method(*class, name.clone())
                    }
                };
                self.call_defaults(unit.clone(), args.len());
                self.async_callee(callee);
                if let hir::AsyncCallee::Method { receiver, .. } = callee {
                    self.expr(receiver);
                }
                self.argument_uses(args, Some(unit), false);
                return;
            }
            K::Assign { target, .. } => self.parameter_assignment(target),
            K::Cond { cond, then, els } => {
                self.expr(cond);
                self.expr_use(then, escapes);
                self.expr_use(els, escapes);
                return;
            }
            K::Binary {
                op: hir::BinOp::Or,
                left,
                right,
            } => {
                self.expr_use(left, escapes);
                self.expr_use(right, escapes);
                return;
            }
            K::BoxValue(inner) | K::Cast(inner) => {
                self.expr_use(inner, escapes);
                return;
            }
            K::Prefix { statements, value } => {
                let locals = self.locals.clone();
                for statement in statements {
                    self.stmt(statement);
                }
                self.expr_use(value, escapes);
                self.locals = locals;
                return;
            }
            K::Seq { effects, value } => {
                for effect in effects {
                    self.expr(effect);
                }
                self.expr_use(value, escapes);
                return;
            }
            K::Int(_)
            | K::Float(_)
            | K::Bool(_)
            | K::Str(_)
            | K::Null
            | K::This
            | K::Local(..)
            | K::EnumMember { .. }
            | K::Unary { .. }
            | K::Binary { .. }
            | K::AbsenceTest { .. }
            | K::Zero
            | K::Unassigned
            | K::RawNew { .. }
            | K::Field { .. }
            | K::Length(_)
            | K::Index { .. }
            | K::ArrayLit(_)
            | K::ArraySpreadLit(_)
            | K::Template(_)
            | K::Yield(_)
            | K::AsyncSuspend
            | K::AsyncHandleAwait(_)
            | K::TaskGroup { .. }
            | K::AsyncAll { .. }
            | K::AsyncHandleTransfer { .. } => {}
        }
        for child in expression.children() {
            match child {
                hir::HirChild::Expr(expression) => self.expr(expression),
                hir::HirChild::Stmt(statement) => self.stmt(statement),
            }
        }
    }
}
