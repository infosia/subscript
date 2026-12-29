//! The "can raise" fact of `compiler.md` §115.6 rule 3.
//!
//! A function can raise when its body holds a `throw`, a built-in call
//! that calls a script callback, an indirect call, or a call to a
//! function that can raise. The fact is derived one time, here, after the
//! check. `Expr::trap_sites_with_lookup` reads it to give a call its raise site, and
//! each engine reads the copy that LIR carries. No engine derives it
//! again.
//!
//! A `JSON.parse` call is a call to its generated root helper, whose body
//! holds the `throw` of each parse failure (`compiler.md` §115.7), so the
//! rule makes it a raise site of its caller with no case of its own.
//!
//! An exception that leaves an `async` body completes its handle, and an
//! `await` of the handle raises it (§116.1 rules 1 and 2). So an `await`
//! is a raise site of its function: the `await` of a held handle always,
//! and the `await` of a direct call when its callee can raise. An async
//! function can raise by the same rule as any other function. The call
//! that creates the handle is not a raise site (§116.2 rule 4).
//!
//! A generator never raises to its consumer. Its body is a boundary: an
//! exception that leaves it becomes the uncaught-exception trap there
//! (§115.4 item 3, §116.1 rule 7). So a generator `next()` is not a raise
//! site.
//!
//! A lambda body is a separate function. Its `throw` makes the lambda
//! raise, not the function that creates the lambda: the lambda runs only
//! through an indirect call or a built-in callback, and both are raise
//! sites of their own.

use crate::hir::{
    AsyncCallee, Callee, ClassDef, Expr, ExprKind, ExpressionOwner, ExpressionOwnerMut, Function,
    HirChild, HirChildMut, Module, Stmt, Symbol,
};
use crate::types::Type;

/// A function lookup for one state of the declaration lists of a module.
#[non_exhaustive]
pub struct FunctionLookup<'a> {
    module: &'a Module,
    // compiler.md §440 rule 5: addresses stay valid until the facts are written.
    function_facts: std::collections::HashMap<usize, (bool, Vec<bool>)>,
    default_facts: std::collections::HashMap<crate::hir::LambdaId, Vec<bool>>,
    tables: std::borrow::Cow<'a, FunctionTables>,
    lambda_owners: std::collections::HashMap<crate::hir::LambdaId, &'a Expr>,
}

/// List indices stay valid while the raise fixed point changes only facts.
#[derive(Clone)]
struct FunctionTables {
    handle_classes: Vec<crate::types::HandleClass>,
    foreign: std::collections::HashMap<String, usize>,
    functions: std::collections::HashMap<Symbol, usize>,
    async_functions: std::collections::HashSet<Symbol>,
    completions: std::collections::HashSet<String>,
    methods: std::collections::HashMap<(usize, Symbol), usize>,
}
impl<'a> FunctionLookup<'a> {
    pub(crate) fn handle_classes(&self) -> &[crate::types::HandleClass] {
        &self.tables.handle_classes
    }

    /// Builds first-entry tables. The borrow prevents changes to the lists.
    #[must_use]
    pub fn new(module: &'a Module) -> Self {
        let mut async_functions = std::collections::HashSet::new();
        let mut functions = std::collections::HashMap::new();
        let mut methods = std::collections::HashMap::new();
        for (index, function) in module.functions.iter().enumerate() {
            if function.is_async {
                async_functions.insert(function.symbol.clone());
            }
            functions.entry(function.symbol.clone()).or_insert(index);
        }
        for (class, definition) in module.classes.iter().enumerate() {
            for (index, method) in definition.methods.iter().enumerate() {
                methods
                    .entry((class, method.symbol.clone()))
                    .or_insert(index);
            }
        }
        let mut completions = std::collections::HashSet::new();
        let mut foreign = std::collections::HashMap::new();
        for (index, function) in module.foreign_fns.iter().enumerate() {
            if function.completion_result.is_some() {
                completions.insert(function.name.clone());
            }
            foreign.entry(function.name.clone()).or_insert(index);
        }
        Self {
            module,
            function_facts: Default::default(),
            default_facts: Default::default(),
            lambda_owners: module.lambda_owners().unwrap_or_default(),
            tables: std::borrow::Cow::Owned(FunctionTables {
                handle_classes: module
                    .classes
                    .iter()
                    .map(crate::types::HandleClass::from)
                    .collect(),
                foreign,
                completions,
                async_functions,
                functions,
                methods,
            }),
        }
    }
    /// The module whose lists are indexed by this table.
    #[must_use]
    pub fn module(&self) -> &'a Module {
        self.module
    }

    /// Whether any foreign declaration for the name has a completion result.
    #[must_use]
    pub fn has_completion(&self, name: &str) -> bool {
        self.tables.completions.contains(name)
    }
    /// Whether any free function for the symbol is async.
    #[must_use]
    pub fn has_async_function(&self, symbol: &Symbol) -> bool {
        self.tables.async_functions.contains(symbol)
    }
    /// Gives the first foreign function for the name.
    #[must_use]
    pub fn foreign(&self, name: &str) -> Option<&'a crate::hir::ForeignFn> {
        self.tables
            .foreign
            .get(name)
            .map(|&index| &self.module.foreign_fns[index])
    }
    /// Gives the first free function for the symbol.
    #[must_use]
    pub fn function(&self, symbol: &Symbol) -> Option<&'a Function> {
        self.tables
            .functions
            .get(symbol)
            .map(|&index| &self.module.functions[index])
    }
    /// Gives the first method for the receiver and symbol.
    #[must_use]
    pub fn method(&self, receiver: &Type, name: &Symbol) -> Option<&'a Function> {
        let Type::Class(class) = receiver else {
            return None;
        };
        self.tables
            .methods
            .get(&(class.0, name.clone()))
            .map(|&index| &self.module.classes[class.0].methods[index])
    }
}
/// Sets [`Function::can_raise`] on every function, constructor, and
/// method of `module`, to the least fixed point of the rule.
pub(crate) fn decide_can_raise(module: &mut Module) {
    let mut lookup = FunctionLookup::new(module);
    loop {
        let mut changed = false;
        let defaults: Vec<_> = lookup
            .lambda_owners
            .iter()
            .map(|(id, owner)| {
                let ExprKind::Lambda { params, .. } = &owner.kind else {
                    unreachable!()
                };
                (
                    *id,
                    params
                        .iter()
                        .map(|p| {
                            p.default
                                .as_ref()
                                .is_some_and(|e| lookup.expression_can_raise(e))
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        for (id, facts) in defaults {
            changed |= lookup.default_facts.get(&id) != Some(&facts);
            lookup.default_facts.insert(id, facts);
        }
        for function in module.functions.iter().chain(
            module
                .classes
                .iter()
                .flat_map(|c| c.ctor.iter().chain(&c.methods)),
        ) {
            let facts = (
                lookup.body_fact(function)
                    || (!is_boundary(function) && lookup.function_body_can_raise(function)),
                function
                    .params
                    .iter()
                    .map(|p| {
                        p.default
                            .as_ref()
                            .is_some_and(|e| lookup.expression_can_raise(e))
                    })
                    .collect::<Vec<_>>(),
            );
            let key = function as *const Function as usize;
            changed |= lookup.function_facts.get(&key) != Some(&facts);
            lookup.function_facts.insert(key, facts);
        }
        if !changed {
            break;
        }
    }
    let mut lambdas = Vec::new();
    for owner in module.expression_owners() {
        match owner {
            ExpressionOwner::Expr(e) => lambda_facts(&lookup, e, &mut lambdas),
            ExpressionOwner::Body { statements, .. } => {
                for s in statements {
                    lambda_facts_in_statement(&lookup, s, &mut lambdas);
                }
            }
        }
    }
    let initializer = lookup.statements_can_raise(&module.top_level)
        || module
            .globals
            .iter()
            .any(|g| lookup.expression_can_raise(&g.init));
    let facts = lookup.function_facts;
    for function in module.functions.iter_mut().chain(
        module
            .classes
            .iter_mut()
            .flat_map(|c| c.ctor.iter_mut().chain(&mut c.methods)),
    ) {
        if let Some((body, defaults)) = facts.get(&(function as *const Function as usize)) {
            function.can_raise = *body;
            for (p, fact) in function.params.iter_mut().zip(defaults) {
                p.default_can_raise = *fact;
            }
        }
    }
    let mut facts = lambdas.into_iter();
    for owner in module.expression_owners_mut() {
        match owner {
            ExpressionOwnerMut::Expr(e) => set_lambda_facts(e, &mut facts),
            ExpressionOwnerMut::Body(statements) => {
                for s in statements {
                    set_lambda_facts_in_statement(s, &mut facts);
                }
            }
        }
    }
    module.initializer_can_raise = initializer;
}

/// The fact of each lambda below `expression`, in pre-order.
fn lambda_facts(
    module: &FunctionLookup<'_>,
    expression: &Expr,
    facts: &mut Vec<(bool, Vec<bool>)>,
) {
    if let ExprKind::Lambda { body, params, .. } = &expression.kind {
        facts.push((
            module.statements_can_raise(body),
            params
                .iter()
                .map(|parameter| {
                    parameter
                        .default
                        .as_ref()
                        .is_some_and(|default| module.expression_can_raise(default))
                })
                .collect(),
        ));
    }
    for child in expression.children() {
        match child {
            HirChild::Expr(child) => lambda_facts(module, child, facts),
            HirChild::Stmt(child) => lambda_facts_in_statement(module, child, facts),
        }
    }
}

fn lambda_facts_in_statement(
    module: &FunctionLookup<'_>,
    statement: &Stmt,
    facts: &mut Vec<(bool, Vec<bool>)>,
) {
    for child in statement.children() {
        match child {
            HirChild::Expr(child) => lambda_facts(module, child, facts),
            HirChild::Stmt(child) => lambda_facts_in_statement(module, child, facts),
        }
    }
}

/// Writes the facts of [`lambda_facts`] back, in the same pre-order.
fn set_lambda_facts(expression: &mut Expr, facts: &mut impl Iterator<Item = (bool, Vec<bool>)>) {
    if let ExprKind::Lambda {
        can_raise, params, ..
    } = &mut expression.kind
    {
        let (body, defaults) = facts.next().unwrap_or((true, vec![true; params.len()]));
        *can_raise = body;
        for (parameter, default) in params.iter_mut().zip(defaults) {
            parameter.default_can_raise = default;
        }
    }
    for child in expression.children_mut() {
        match child {
            HirChildMut::Expr(child) => set_lambda_facts(child, facts),
            HirChildMut::Stmt(child) => set_lambda_facts_in_statement(child, facts),
        }
    }
}

fn set_lambda_facts_in_statement(
    statement: &mut Stmt,
    facts: &mut impl Iterator<Item = (bool, Vec<bool>)>,
) {
    for child in statement.children_mut() {
        match child {
            HirChildMut::Expr(child) => set_lambda_facts(child, facts),
            HirChildMut::Stmt(child) => set_lambda_facts_in_statement(child, facts),
        }
    }
}

/// Whether the body of `function` is an exception boundary: a generator
/// body (`compiler.md` §115.4 item 3).
fn is_boundary(function: &Function) -> bool {
    function.is_generator
}

#[cfg(test)]
impl Module {
    /// Whether the statements can raise under the current module facts.
    #[must_use]
    pub fn statements_can_raise(&self, statements: &[Stmt]) -> bool {
        FunctionLookup::new(self).statements_can_raise(statements)
    }
    /// Whether the expression can raise under the current module facts.
    #[must_use]
    pub fn expression_can_raise(&self, expression: &Expr) -> bool {
        FunctionLookup::new(self).expression_can_raise(expression)
    }
}
impl FunctionLookup<'_> {
    /// Whether these statements can leave an exception pending, under the
    /// current [`Function::can_raise`] facts of the module.
    ///
    /// The walk does not enter a lambda body.
    #[must_use]
    pub fn statements_can_raise(&self, statements: &[Stmt]) -> bool {
        statements
            .iter()
            .any(|statement| self.statement_can_raise(statement))
    }

    /// Whether this expression can leave an exception pending, under the
    /// current [`Function::can_raise`] facts of the module.
    ///
    /// The walk does not enter a lambda body.
    #[must_use]
    pub fn expression_can_raise(&self, expression: &Expr) -> bool {
        let own = match &expression.kind {
            ExprKind::Call { callee, args, .. } => {
                call_can_raise(self, callee, args)
                    || self.call_defaults_can_raise(callee, args.len())
            }
            ExprKind::New { class, args } => self
                .module()
                .classes
                .get(class.0)
                .is_some_and(|class| self.construction_can_raise(class, args.len())),
            // A descriptor literal evaluates the initializer of each
            // omitted field. The children hold the explicit values.
            ExprKind::DescriptorLit { class, fields } => {
                self.module().classes.get(class.0).is_some_and(|class| {
                    class.fields.iter().zip(fields).any(|(field, value)| {
                        value.is_none()
                            && field
                                .init
                                .as_ref()
                                .is_some_and(|init| self.expression_can_raise(init))
                    })
                })
            }
            ExprKind::AsyncCall { callee, args } => {
                async_callee_can_raise(self, callee)
                    || self.async_defaults_can_raise(callee, args.len())
            }
            ExprKind::AsyncHandleCreate { callee, args, .. } => {
                self.async_defaults_can_raise(callee, args.len())
            }
            ExprKind::AsyncHandleAwait(_) => true,
            ExprKind::Lambda { .. } => return false,
            _ => false,
        };
        own || expression.children().into_iter().any(|child| match child {
            crate::hir::HirChild::Expr(child) => self.expression_can_raise(child),
            crate::hir::HirChild::Stmt(child) => self.statement_can_raise(child),
        })
    }

    fn statement_can_raise(&self, statement: &Stmt) -> bool {
        match statement {
            Stmt::Throw { .. } => return true,
            // A hook that raises on a normal exit leaves the scope with
            // an exception (`compiler.md` §115.5 rule 3). A hook that
            // raises on the exception edge traps (rule 7).
            Stmt::Using {
                bindings,
                body,
                finalizer,
                pos: _,
            } => {
                return self.statements_can_raise(body)
                    || finalizer
                        .as_ref()
                        .is_some_and(|body| self.statements_can_raise(body))
                    || bindings
                        .iter()
                        .any(|binding| self.statement_can_raise(&binding.hook()));
            }
            Stmt::Let { .. }
            | Stmt::Expr(_)
            | Stmt::Return { .. }
            | Stmt::If {
                cond: _,
                then: _,
                els: _,
                pos: _,
            }
            | Stmt::While {
                cond: _,
                body: _,
                pos: _,
            }
            | Stmt::DoWhile {
                cond: _,
                body: _,
                pos: _,
            }
            | Stmt::For {
                init: _,
                cond: _,
                step: _,
                body: _,
                pos: _,
            }
            | Stmt::ForOf {
                name: _,
                ty: _,
                subject: _,
                kind: _,
                body: _,
                pos: _,
            }
            | Stmt::GeneratorForOf {
                name: _,
                ty: _,
                mutable: _,
                subject: _,
                body: _,
                pos: _,
            }
            | Stmt::Switch {
                disc: _,
                cases: _,
                pos: _,
            }
            | Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::Block(_)
            | Stmt::Try {
                body: _,
                binding: _,
                handler: _,
                pos: _,
            } => {}
        }
        statement.children().into_iter().any(|child| match child {
            crate::hir::HirChild::Expr(child) => self.expression_can_raise(child),
            crate::hir::HirChild::Stmt(child) => self.statement_can_raise(child),
        })
    }

    fn body_fact(&self, function: &Function) -> bool {
        self.function_facts
            .get(&(function as *const Function as usize))
            .map_or(function.can_raise, |f| f.0)
    }

    fn defaults_fact(&self, function: &Function, supplied: usize) -> bool {
        self.function_facts
            .get(&(function as *const Function as usize))
            .map_or_else(
                || {
                    function
                        .params
                        .iter()
                        .skip(supplied)
                        .any(|p| p.default_can_raise)
                },
                |f| f.1.iter().skip(supplied).any(|fact| *fact),
            )
    }

    fn function_body_can_raise(&self, function: &Function) -> bool {
        self.statements_can_raise(&function.body)
    }

    /// A construction runs the field initializers, the defaults of the
    /// absent arguments, and the constructor (`compiler.md` §57.1).
    fn construction_can_raise(&self, class: &ClassDef, supplied: usize) -> bool {
        class
            .fields
            .iter()
            .filter_map(|field| field.init.as_ref())
            .any(|init| self.expression_can_raise(init))
            || class.ctor.as_ref().is_some_and(|constructor| {
                self.body_fact(constructor) || self.defaults_fact(constructor, supplied)
            })
    }

    /// The caller evaluates the defaults of the absent arguments.
    fn call_defaults_can_raise(&self, callee: &Callee, supplied: usize) -> bool {
        if let Some(defaults) = callee.lambda_defaults() {
            // compiler.md §440 rule 5: read the default at its owner.
            return self.lambda_owners.get(&defaults.id).is_none_or(|owner| {
                let ExprKind::Lambda { params, .. } = &owner.kind else {
                    return true;
                };
                self.default_facts.get(&defaults.id).map_or_else(
                    || params.iter().skip(supplied).any(|p| p.default_can_raise),
                    |facts| facts.iter().skip(supplied).any(|fact| *fact),
                )
            });
        }
        let function = match callee {
            Callee::Func(name) => self.function(name),
            Callee::Method { recv, name } => self.method(&recv.ty, name),
            _ => None,
        };
        function.is_some_and(|function| self.defaults_fact(function, supplied))
    }

    fn async_defaults_can_raise(&self, callee: &AsyncCallee, supplied: usize) -> bool {
        let function = match callee {
            AsyncCallee::Function(name) => self.function(name),
            AsyncCallee::Method { class, name, .. } => self.method(&Type::Class(*class), name),
        };
        function.is_some_and(|function| self.defaults_fact(function, supplied))
    }
}

/// Whether the `await` of a direct call to `callee` is a raise site
/// (`compiler.md` §116.1 rule 2): its target async function can raise.
pub(crate) fn async_callee_can_raise(module: &FunctionLookup<'_>, callee: &AsyncCallee) -> bool {
    match callee {
        AsyncCallee::Function(name) => module
            .function(name)
            .is_some_and(|function| module.body_fact(function)),
        AsyncCallee::Method { class, name, .. } => module
            .method(&Type::Class(*class), name)
            .is_some_and(|method| module.body_fact(method)),
    }
}

/// Whether a call to `callee` with `args` is a raise site
/// (`compiler.md` §115.6 rule 3).
///
/// A direct call or a method call raises when its target can raise. A call
/// that creates an async handle never raises (§116.2 rule 4). An
/// indirect call always raises. A built-in call raises when it calls
/// a script callback, because the callback's exception propagates to
/// the caller of the built-in (§115.4). A foreign call never raises: a
/// host callback is a boundary (§115.4 item 5).
pub(crate) fn call_can_raise(module: &FunctionLookup<'_>, callee: &Callee, _args: &[Expr]) -> bool {
    match callee {
        Callee::Func(name) => module
            .function(name)
            .is_some_and(|function| module.body_fact(function) && !function.is_async),
        Callee::Method { recv, name } => module
            .method(&recv.ty, name)
            .is_some_and(|method| module.body_fact(method) && !method.is_async),
        Callee::Value(_) | Callee::NamedLambda { .. } => true,
        Callee::LambdaSelf { is_async, .. } => !is_async,
        Callee::Standard(_)
        | Callee::Text(_)
        | Callee::Foreign(_)
        | Callee::Worker(_)
        | Callee::Json(_) => false,
        Callee::Ambient(_)
        | Callee::ContextBytes { .. }
        | Callee::Math(_)
        | Callee::Num(_)
        | Callee::Date(_)
        | Callee::Str(_)
        | Callee::Regex(_) => false,
        Callee::Arr(op) => op.takes_callback(),
        Callee::Map(op) => matches!(op, crate::hir::MapFn::ForEach | crate::hir::MapFn::GroupBy),
        Callee::Set(op) => matches!(op, crate::hir::SetFn::ForEach),
    }
}

/// Whether a construction of `class` is a raise site: its constructor
/// can raise.
pub(crate) fn construction_call_can_raise(class: &ClassDef) -> bool {
    class
        .ctor
        .as_ref()
        .is_some_and(|constructor| constructor.can_raise)
}

#[cfg(test)]
mod tests {
    use crate::{check_program, SourceFile};

    fn module(source: &str) -> crate::hir::Module {
        check_program(&[SourceFile::new("raise.ts", source)]).expect("checks clean")
    }

    fn function<'m>(module: &'m crate::hir::Module, name: &str) -> &'m crate::hir::Function {
        module
            .functions
            .iter()
            .find(|function| function.name == name)
            .expect("function")
    }

    #[test]
    fn named_and_self_default_facts_use_the_owner() {
        for (default, raises) in [("\"default\"", false), ("fail()", true)] {
            let checked = module(&format!(
                r#"
function fail(): string {{ throw new Error("fail"); }}
export function main(): void {{
    const rec = (n: i32, s: string = {default}): string => {{
        if (n > 0) return rec(n - 1);
        return s;
    }};
    rec(1);
}}
"#
            ));
            let main = function(&checked, "main");
            let crate::hir::Stmt::Let { init, .. } = &main.body[0] else {
                panic!("lambda")
            };
            let crate::hir::ExprKind::Lambda { body, .. } = &init.kind else {
                panic!("lambda")
            };
            let crate::hir::Stmt::If { then, .. } = &body[0] else {
                panic!("self-call branch")
            };
            let crate::hir::Stmt::Return {
                value: Some(self_call),
                ..
            } = &then[0]
            else {
                panic!("self-call")
            };
            let crate::hir::Stmt::Expr(named_call) = &main.body[1] else {
                panic!("named call")
            };
            for call in [self_call, named_call] {
                let crate::hir::ExprKind::Call { callee, .. } = &call.kind else {
                    panic!("call")
                };
                let defaults = callee.lambda_defaults().expect("omitted defaults");
                let owners = checked.lambda_owners().expect("unique owners");
                let crate::hir::ExprKind::Lambda { params, .. } = &owners[&defaults.id].kind else {
                    panic!("owner")
                };
                assert_eq!(params[1].default_can_raise, raises);
                let lookup = super::FunctionLookup::new(&checked);
                assert_eq!(lookup.call_defaults_can_raise(callee, 1), raises);
            }
        }
    }

    #[test]
    fn missing_default_owner_can_raise() {
        let checked =
            module("export function main(): void { const f = (n: i32 = 1): i32 => n; f(); }");
        let crate::hir::Stmt::Expr(call) = &function(&checked, "main").body[1] else {
            panic!("call")
        };
        let crate::hir::ExprKind::Call { callee, .. } = &call.kind else {
            panic!("call")
        };
        let mut lookup = super::FunctionLookup::new(&checked);
        lookup.lambda_owners.clear();
        assert!(lookup.call_defaults_can_raise(callee, 0));
    }

    #[test]
    fn the_fact_follows_throw_calls_and_indirect_calls() {
        let module = module(
            "function thrower(): void { throw new Error(\"x\"); }\n\
             function caller(): void { thrower(); }\n\
             function outer(): void { caller(); }\n\
             function quiet(): i32 { return 1; }\n\
             function indirect(f: () => void): void { f(); }\n\
             function callback(values: i32[]): void {\n\
               values.forEach((value: i32): void => { print(`${value}`); });\n\
             }\n\
             function makesLambda(): void {\n\
               const f = (): void => { throw new Error(\"y\"); };\n\
             }\n\
             export function main(): void { quiet(); }\n",
        );
        assert!(function(&module, "thrower").can_raise);
        assert!(function(&module, "caller").can_raise);
        assert!(function(&module, "outer").can_raise);
        assert!(!function(&module, "quiet").can_raise);
        assert!(function(&module, "indirect").can_raise);
        assert!(function(&module, "callback").can_raise);
        assert!(
            !function(&module, "makesLambda").can_raise,
            "a lambda body raises for the lambda, not for its creator"
        );
        assert!(!function(&module, "main").can_raise);
    }

    #[test]
    fn an_await_raises_and_a_generator_never_raises_to_its_consumer() {
        let raising = module(
            "async function load(): Promise<i32> { throw new Error(\"x\"); }\n\
             async function quiet(): Promise<i32> { return 1; }\n\
             function* numbers(): Generator<i32> { throw new Error(\"y\"); }\n\
             async function direct(): Promise<i32> { return await load(); }\n\
             async function directQuiet(): Promise<i32> { return await quiet(); }\n\
             async function held(): Promise<i32> {\n\
             \x20 const h: Promise<i32> = quiet();\n\
             \x20 return await h;\n\
             }\n\
             async function creates(): Promise<i32> {\n\
             \x20 const h: Promise<i32> = load();\n\
             \x20 await Context.suspend();\n\
             \x20 return 1 + await h;\n\
             }\n\
             function consumer(): void { for (const n of numbers()) { print(`${n}`); } }\n\
             export async function main(): Promise<void> {\n\
             \x20 print(`${await direct()} ${await directQuiet()} ${await held()} ${await creates()}`);\n\
             \x20 consumer();\n\
             }\n",
        );
        assert!(
            function(&raising, "load").can_raise,
            "compiler.md §116.1 rule 1: an async body that throws can raise"
        );
        assert!(
            !function(&raising, "quiet").can_raise,
            "the control: an async body with no raise site"
        );
        assert!(
            function(&raising, "direct").can_raise,
            "the await of a direct call to a raising target is a raise site"
        );
        assert!(
            !function(&raising, "directQuiet").can_raise,
            "the await of a direct call to a quiet target is not"
        );
        assert!(
            function(&raising, "held").can_raise,
            "the await of a held handle is a raise site"
        );
        assert!(function(&raising, "creates").can_raise);
        assert!(!function(&raising, "numbers").can_raise);
        assert!(
            !function(&raising, "consumer").can_raise,
            "a generator body stays a boundary"
        );
        assert!(function(&raising, "main").can_raise);
        let quiet_creation = module(
            "async function load(): Promise<i32> { throw new Error(\"x\"); }\n\
             class Holder { job: Promise<i32>; constructor(job: Promise<i32>) { this.job = job; } }\n\
             function keep(): Holder { return new Holder(load()); }\n\
             export async function main(): Promise<void> {\n\
             \x20 const holder: Holder = keep();\n\
             \x20 print(`${await holder.job}`);\n\
             }\n",
        );
        assert!(
            !function(&quiet_creation, "keep").can_raise,
            "compiler.md §116.2 rule 4: the call that creates a handle is not a raise site"
        );
        assert!(function(&quiet_creation, "main").can_raise);
    }

    #[test]
    fn a_construction_raises_through_its_constructor() {
        let module = module(
            "class Strict {\n\
               value: i32;\n\
               constructor(value: i32) {\n\
                 if (value < 0) { throw new Error(\"negative\"); }\n\
                 this.value = value;\n\
               }\n\
             }\n\
             function build(): i32 { return new Strict(1).value; }\n\
             export function main(): void { print(`${build()}`); }\n",
        );
        let strict = module
            .classes
            .iter()
            .find(|class| class.name == "Strict")
            .expect("class");
        assert!(strict.ctor.as_ref().expect("constructor").can_raise);
        assert!(function(&module, "build").can_raise);
        assert!(function(&module, "main").can_raise);
    }

    #[test]
    fn a_using_scope_raises_through_its_body_or_a_hook() {
        let module = module(
            "class Quiet { [Symbol.dispose](): void { print(\"q\"); } }\n\
             class Loud { [Symbol.dispose](): void { throw new Error(\"x\"); } }\n\
             function thrower(): void { throw new Error(\"y\"); }\n\
             function quietScope(): void { using q = new Quiet(); print(\"body\"); }\n\
             function loudHook(): void { using l = new Loud(); print(\"body\"); }\n\
             function raisingBody(): void { using q = new Quiet(); thrower(); }\n\
             export function main(): void { quietScope(); }\n",
        );
        assert!(
            !function(&module, "quietScope").can_raise,
            "the control: no raise in the body or the hook"
        );
        assert!(
            function(&module, "loudHook").can_raise,
            "a hook that raises on a normal exit (compiler.md §115.5 rule 3)"
        );
        assert!(function(&module, "raisingBody").can_raise);
        let loud = function(&module, "loudHook");
        assert!(matches!(
            loud.body.as_slice(),
            [
                crate::hir::Stmt::Let { .. },
                crate::hir::Stmt::Using {
                    bindings: _,
                    body: _,
                    finalizer: _,
                    pos: _
                }
            ]
        ));
        assert!(module.statements_can_raise(&loud.body[1..]));
    }

    #[test]
    fn a_lambda_and_the_initializer_carry_their_own_fact() {
        fn lambda_facts(statements: &[crate::hir::Stmt]) -> Vec<bool> {
            statements
                .iter()
                .filter_map(|statement| match statement {
                    crate::hir::Stmt::Let { init, .. } => match &init.kind {
                        crate::hir::ExprKind::Lambda { can_raise, .. } => Some(*can_raise),
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        }
        let raising = module(
            "function thrower(): i32 { throw new Error(\"x\"); }\n\
             const start: i32 = thrower();\n\
             function makes(): void {\n\
               const f = (): void => { throw new Error(\"y\"); };\n\
               const g = (): void => { print(\"g\"); };\n\
               const h = (): void => { g(); };\n\
             }\n\
             export function main(): void { print(`${start}`); }\n",
        );
        assert_eq!(
            lambda_facts(&function(&raising, "makes").body),
            [true, false, true],
            "a throw, a quiet body, and an indirect call"
        );
        assert!(raising.initializer_can_raise);
        let quiet = module(
            "const start: i32 = 1;\n\
             export function main(): void { print(`${start}`); }\n",
        );
        assert!(
            !quiet.initializer_can_raise,
            "the control: a quiet initializer"
        );
    }

    #[test]
    fn statements_and_expressions_answer_under_the_module_facts() {
        let module = module(
            "function thrower(): i32 { throw new Error(\"x\"); }\n\
             export function main(): void { print(`${thrower()}`); }\n",
        );
        let main = function(&module, "main");
        assert!(module.statements_can_raise(&main.body));
        let quiet = module
            .classes
            .iter()
            .find(|class| class.name == "Error")
            .expect("the Error class");
        assert!(!quiet.ctor.as_ref().expect("constructor").can_raise);
        let crate::hir::Stmt::Expr(print) = &main.body[0] else {
            panic!("expression statement");
        };
        assert!(module.expression_can_raise(print));
    }
}
