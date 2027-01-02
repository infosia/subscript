//! Checks initializer read routes under compiler.md §137 rules 5, 5a, and 5b.

use super::*;

mod values;
use crate::check::rejection::{diagnostic, RejectionFailure, RejectionSite};
use values::{ModuleCallSource, ModuleValueFlow, ModuleValues};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
enum ModuleFunction {
    Free(hir::Symbol),
    Constructor(ClassId),
    Method(ClassId, hir::Symbol),
    Lambda(hir::LambdaId),
    Default(Box<ModuleFunction>, usize),
}

#[derive(Clone, Default)]
struct ModuleEffects {
    accesses: std::collections::BTreeSet<String>,
    calls: Vec<(ModuleFunction, String)>,
    made: Vec<ModuleFunction>,
    indirect: Vec<ModuleValues>,
    call_sources: Vec<ModuleCallSource>,
    arguments: Vec<(ModuleValues, Vec<ModuleValues>)>,
    escapes: Vec<ModuleValues>,
    parameters: Vec<ModuleValues>,
    assigned_parameters: HashSet<(ModuleFunction, usize)>,
    lambdas: HashMap<ModuleFunction, ModuleEffects>,
}

struct ModuleEffectScanner<'a> {
    owners: Option<&'a HashMap<hir::LambdaId, &'a hir::Expr>>,
    classes: &'a [hir::ClassDef],
    methods: std::rc::Rc<HashSet<(ClassId, hir::Symbol)>>,
    generators: Option<&'a HashSet<ModuleFunction>>,
    defaults: Option<&'a HashMap<ModuleFunction, Vec<(usize, String)>>>,
    ambiguous_class_names: Option<&'a HashSet<&'a str>>,
    effects: ModuleEffects,
    lambda_name: String,
    locals: HashMap<String, ModuleValues>,
    diagnosed_accesses: &'a [Pos],
}

#[derive(Debug, PartialEq)]
struct ModuleRoute {
    parent: Option<usize>,
    label: Option<String>,
}

#[derive(Debug, PartialEq)]
struct ModuleReads {
    accesses: BTreeMap<String, usize>,
    routes: Vec<ModuleRoute>,
    #[cfg(test)]
    queue_pops: usize,
}

impl ModuleReads {
    fn route(&self, mut index: usize) -> Vec<&str> {
        let mut route = Vec::new();
        loop {
            let link = &self.routes[index];
            if let Some(label) = &link.label {
                route.push(label.as_str());
            }
            let Some(parent) = link.parent else { break };
            index = parent;
        }
        route.reverse();
        route
    }
}

struct ModuleItemScan<'a> {
    summaries: &'a HashMap<ModuleFunction, ModuleEffects>,
    memo: HashSet<ModuleFunction>,
    queue: std::collections::VecDeque<(&'a ModuleEffects, usize)>,
    reads: ModuleReads,
}

impl<'a> ModuleItemScan<'a> {
    fn enqueue(
        &mut self,
        unit: &ModuleFunction,
        parent: usize,
        label: Option<&str>,
    ) -> Result<(), RejectionFailure> {
        let summary = self.summaries.get(unit).ok_or_else(|| {
            RejectionFailure::new(
                RejectionSite::InitializerMissingSummary,
                "internal error: made function value has no summary".to_string(),
            )
        })?;
        if self.memo.insert(unit.clone()) {
            let index = self.reads.routes.len();
            self.reads.routes.push(ModuleRoute {
                parent: Some(parent),
                label: label.map(str::to_string),
            });
            self.queue.push_back((summary, index));
        }
        Ok(())
    }
}

// compiler.md §405 rule 1: an empty lambda contributes no route or flow effect.
fn route_inert(unit: &ModuleFunction, summaries: &HashMap<ModuleFunction, ModuleEffects>) -> bool {
    matches!(unit, ModuleFunction::Lambda(_))
        && summaries.get(unit).is_some_and(|s| {
            s.accesses.is_empty()
                && s.calls.is_empty()
                && s.made.is_empty()
                && s.indirect.is_empty()
                && s.call_sources.is_empty()
                && s.arguments.is_empty()
                && s.escapes.iter().all(ModuleValues::is_empty)
                && s.parameters.is_empty()
                && s.assigned_parameters.is_empty()
                && s.lambdas.is_empty()
        })
}

#[derive(Default)]
struct ModuleRouteScan {
    made: HashSet<ModuleFunction>,
    made_order: Vec<ModuleFunction>,
    flow: ModuleValueFlow,
}

impl ModuleRouteScan {
    fn resolve<'a>(
        &mut self,
        effects: &'a ModuleEffects,
        summaries: &'a HashMap<ModuleFunction, ModuleEffects>,
    ) -> Result<ModuleReads, RejectionFailure> {
        let mut item = ModuleItemScan {
            summaries,
            memo: HashSet::new(),
            queue: std::collections::VecDeque::from([(effects, 0)]),
            reads: ModuleReads {
                accesses: BTreeMap::new(),
                routes: vec![ModuleRoute {
                    parent: None,
                    label: None,
                }],
                #[cfg(test)]
                queue_pops: 0,
            },
        };
        self.flow.add(effects);
        let mut indirect = Vec::new();
        let mut indirect_route = None;
        loop {
            while let Some((summary, route)) = item.queue.pop_front() {
                #[cfg(test)]
                {
                    item.reads.queue_pops += 1;
                    chain_cost::route_visit();
                }
                for name in &summary.accesses {
                    item.reads.accesses.entry(name.clone()).or_insert(route);
                }
                for unit in &summary.made {
                    if route_inert(unit, summaries) {
                        continue;
                    }
                    if self.made.insert(unit.clone()) {
                        self.made_order.push(unit.clone());
                    }
                    if let Some(summary) = summaries.get(unit) {
                        self.flow.register(unit, summary);
                    }
                }
                let mut sources = summary.indirect.clone();
                for (unit, label) in &summary.calls {
                    if let Some(summary) = summaries.get(unit) {
                        self.flow.register(unit, summary);
                        item.enqueue(unit, route, Some(label))?;
                    } else {
                        sources.push(ModuleValues::unknown());
                        self.flow
                            .call_source(ModuleCallSource::Unspecified(ModuleValues::unknown()));
                    }
                }
                if !sources.is_empty() {
                    let parent = *indirect_route.get_or_insert_with(|| {
                        let parent = item.reads.routes.len();
                        item.reads.routes.push(ModuleRoute {
                            parent: Some(route),
                            label: Some("[indirect call]".to_string()),
                        });
                        parent
                    });
                    for source in sources {
                        indirect.push((source, parent));
                    }
                }
            }
            // compiler.md §382 rule 2: keep pending flow until a route needs indirect targets.
            if !indirect.is_empty() {
                self.flow.solve(summaries);
            }
            for (sources, parent) in &indirect {
                let values = self.flow.route_values(sources);
                // compiler.md §332 rule 4: each source is limited to M(k), in made order.
                for unit in &self.made_order {
                    #[cfg(test)]
                    chain_cost::route_visit();
                    if values.contains(unit) {
                        item.enqueue(unit, *parent, None)?;
                    }
                }
            }
            if item.queue.is_empty() {
                break;
            }
        }
        Ok(item.reads)
    }
}

fn insert_module_summary(
    unit: ModuleFunction,
    mut effects: ModuleEffects,
    summaries: &mut HashMap<ModuleFunction, ModuleEffects>,
) {
    summaries.extend(std::mem::take(&mut effects.lambdas));
    summaries.insert(unit, effects);
}

fn module_data_bindings(
    checker: &Checker<'_>,
    file_order: &[usize],
    file_segments: &[Option<hir::InitializerSegment>],
) -> Vec<String> {
    let mut bindings = Vec::new();
    for &file in file_order {
        if let Some(segment) = &file_segments[file] {
            let mut indices = segment.globals.clone();
            indices.sort_by_key(|&index| (checker.globals[index].initializer_index, index));
            bindings.extend(
                indices
                    .into_iter()
                    .map(|index| checker.globals[index].symbol.full_text().to_string()),
            );
        }
    }
    bindings
}

fn validate_module_segment(
    segment: &hir::InitializerSegment,
    globals: &[hir::Global],
    statements: usize,
) -> Result<(), RejectionFailure> {
    if segment.top_level.start > segment.top_level.end || segment.top_level.end > statements {
        return Err(RejectionFailure::new(
            RejectionSite::InitializerSegmentRange,
            "internal error: initializer segment is outside the module body".to_string(),
        ));
    }
    for &index in &segment.globals {
        let global = globals.get(index).ok_or_else(|| {
            RejectionFailure::new(
                RejectionSite::InitializerMissingGlobal,
                "internal error: initializer owner names a missing global".to_string(),
            )
        })?;
        if !(segment.top_level.start..=segment.top_level.end).contains(&global.initializer_index) {
            return Err(RejectionFailure::new(
                RejectionSite::GlobalInitializerOwnerRange,
                "internal error: global initializer is outside its owner range".to_string(),
            ));
        }
    }
    Ok(())
}

pub(super) fn module_initializer_diagnostics(
    checker: &Checker<'_>,
    file_order: &[usize],
    file_segments: &[Option<hir::InitializerSegment>],
) -> Vec<Diagnostic> {
    for &file in file_order {
        if let Some(segment) = &file_segments[file] {
            if let Err(message) =
                validate_module_segment(segment, &checker.globals, checker.top_level.len())
            {
                return vec![diagnostic(
                    message.site,
                    message.message,
                    Pos::new(&checker.prog.files[file].name, 1, 1),
                )];
            }
        }
    }
    let label = |symbol: &str| {
        identity::declaration_label(
            symbol,
            checker
                .globals
                .iter()
                .map(|g| (g.symbol.full_text(), g.name.as_str(), &g.pos))
                .chain(
                    checker
                        .functions
                        .iter()
                        .map(|f| (f.symbol.full_text(), f.name.as_str(), &f.pos)),
                ),
        )
    };
    let mut bindings = HashMap::new();
    for (index, name) in module_data_bindings(checker, file_order, file_segments)
        .into_iter()
        .enumerate()
    {
        bindings.entry(name).or_insert(index);
    }
    let mut class_names = HashSet::new();
    let mut ambiguous_class_names = HashSet::new();
    for class in &checker.classes {
        if !class_names.insert(class.name.as_str()) {
            ambiguous_class_names.insert(class.name.as_str());
        }
    }
    let generators: HashSet<_> = checker
        .functions
        .iter()
        .filter(|function| function.is_generator)
        .map(|function| ModuleFunction::Free(function.symbol.clone()))
        .chain(
            checker
                .classes
                .iter()
                .enumerate()
                .flat_map(|(index, class)| {
                    class
                        .methods
                        .iter()
                        .filter(|method| method.is_generator)
                        .map(move |method| {
                            ModuleFunction::Method(ClassId(index), method.symbol.clone())
                        })
                }),
        )
        .collect();
    let mut summaries = HashMap::new();
    let mut defaults = HashMap::new();
    let mut declaration_names = HashSet::new();
    let mut ambiguous_declaration_names = HashSet::new();
    for name in checker
        .globals
        .iter()
        .map(|g| g.name.as_str())
        .chain(checker.functions.iter().map(|f| f.name.as_str()))
    {
        if !declaration_names.insert(name) {
            ambiguous_declaration_names.insert(name);
        }
    }
    let default_function_labels: HashMap<_, _> = checker
        .functions
        .iter()
        .filter(|function| function.params.iter().any(|p| p.default.is_some()))
        .map(|function| {
            (
                &function.symbol,
                hir::declaration_label(
                    &function.name,
                    &function.pos,
                    ambiguous_declaration_names.contains(function.name.as_str()),
                ),
            )
        })
        .collect();
    let mut sources = Vec::new();
    for function in &checker.functions {
        sources.push((
            ModuleFunction::Free(function.symbol.clone()),
            &function.params,
        ));
    }
    for (index, class) in checker.classes.iter().enumerate() {
        if let Some(ctor) = &class.ctor {
            sources.push((ModuleFunction::Constructor(ClassId(index)), &ctor.params));
        }
        for method in &class.methods {
            sources.push((
                ModuleFunction::Method(ClassId(index), method.symbol.clone()),
                &method.params,
            ));
        }
    }
    for (unit, params) in &sources {
        defaults.insert(
            unit.clone(),
            params
                .iter()
                .enumerate()
                .filter_map(|(i, p)| {
                    p.default.as_ref().map(|_| {
                        let owner = match unit {
                            ModuleFunction::Free(name) => default_function_labels
                                .get(name)
                                .cloned()
                                .unwrap_or_else(|| source_name(name.full_text())),
                            ModuleFunction::Method(id, name) => {
                                let class = &checker.classes[id.0];
                                hir::declaration_label(
                                    &format!("{}.{}", class.name, source_name(name.full_text())),
                                    &class.pos,
                                    ambiguous_class_names.contains(class.name.as_str()),
                                )
                            }
                            ModuleFunction::Constructor(id) => {
                                let class = &checker.classes[id.0];
                                hir::declaration_label(
                                    &format!("{}.constructor", class.name),
                                    &class.pos,
                                    ambiguous_class_names.contains(class.name.as_str()),
                                )
                            }
                            ModuleFunction::Lambda(_) => "[lambda]".to_string(),
                            ModuleFunction::Default(_, _) => "[default]".to_string(),
                        };
                        (i, format!("{owner} (default of {})", p.name))
                    })
                })
                .collect(),
        );
    }
    let mut owners = HashMap::new();
    let indexed = (|| {
        for value in checker.globals.iter().map(|g| &g.init).chain(
            checker
                .classes
                .iter()
                .flat_map(|c| c.fields.iter().filter_map(|f| f.init.as_ref())),
        ) {
            hir::lambda_index::index_lambda_owners(hir::HirChild::Expr(value), &mut owners)?;
        }
        for function in checker.functions.iter().chain(
            checker
                .classes
                .iter()
                .flat_map(|c| c.ctor.iter().chain(&c.methods)),
        ) {
            for p in &function.params {
                if let Some(v) = &p.default {
                    hir::lambda_index::index_lambda_owners(hir::HirChild::Expr(v), &mut owners)?;
                }
            }
            for s in &function.body {
                hir::lambda_index::index_lambda_owners(hir::HirChild::Stmt(s), &mut owners)?;
            }
        }
        for s in &checker.top_level {
            hir::lambda_index::index_lambda_owners(hir::HirChild::Stmt(s), &mut owners)?;
        }
        Ok::<(), &hir::Expr>(())
    })();
    if let Err(owner) = indexed {
        return vec![diagnostic(
            RejectionSite::InitializerMissingSummary,
            "lambda identity has two owners",
            owner.pos.clone(),
        )];
    }
    let mut scanner_template = ModuleEffectScanner::new(&checker.classes);
    scanner_template.owners = Some(&owners);
    for (unit, params) in sources {
        for (index, param) in params.iter().enumerate() {
            if let Some(value) = &param.default {
                let mut scanner = scanner_template
                    .fresh()
                    .with_generators(&generators)
                    .with_defaults(&defaults)
                    .with_class_labels(&ambiguous_class_names);
                scanner.expr(value);
                insert_module_summary(
                    ModuleFunction::Default(Box::new(unit.clone()), index),
                    scanner.effects,
                    &mut summaries,
                );
            }
        }
    }

    for function in &checker.functions {
        let direct = scanner_template
            .fresh()
            .with_generators(&generators)
            .with_defaults(&defaults)
            .with_class_labels(&ambiguous_class_names)
            .function(function);
        insert_module_summary(
            ModuleFunction::Free(function.symbol.clone()),
            direct,
            &mut summaries,
        );
    }
    for (index, class) in checker.classes.iter().enumerate() {
        let class_id = ClassId(index);
        let constructor = scanner_template
            .fresh()
            .with_generators(&generators)
            .with_defaults(&defaults)
            .with_class_labels(&ambiguous_class_names)
            .constructor(class, class_id);
        insert_module_summary(
            ModuleFunction::Constructor(class_id),
            constructor,
            &mut summaries,
        );
        for method in &class.methods {
            let direct = scanner_template
                .fresh()
                .with_generators(&generators)
                .with_defaults(&defaults)
                .with_class_labels(&ambiguous_class_names)
                .function_unit(
                    method,
                    ModuleFunction::Method(class_id, method.symbol.clone()),
                );
            insert_module_summary(
                ModuleFunction::Method(class_id, method.symbol.clone()),
                direct,
                &mut summaries,
            );
        }
    }

    let scanner = || {
        scanner_template
            .fresh()
            .with_generators(&generators)
            .with_defaults(&defaults)
            .with_class_labels(&ambiguous_class_names)
            .with_diagnosed_accesses(&checker.diagnosed_class_accesses)
    };
    let mut global_effects = Vec::new();
    for global in &checker.globals {
        let mut scanner = scanner().with_lambda_name(&global.name);
        scanner.expr_use(&global.init, global.mutable);
        summaries.extend(std::mem::take(&mut scanner.effects.lambdas));
        global_effects.push(scanner.effects);
    }
    let mut statement_effects = Vec::new();
    for statement in &checker.top_level {
        let mut scanner = scanner();
        scanner.stmt(statement);
        summaries.extend(std::mem::take(&mut scanner.effects.lambdas));
        statement_effects.push(scanner.effects);
    }

    let mut diagnostics = Vec::new();
    let mut initialized = HashSet::new();
    let mut scan = ModuleRouteScan::default();
    for global in &checker.globals {
        if !global.mutable {
            scan.flow.globals.insert(
                global.symbol.clone(),
                scanner_template
                    .fresh()
                    .with_generators(&generators)
                    .values(&global.init),
            );
        }
    }
    scan.flow.preload_escapes(
        summaries
            .values()
            .chain(&global_effects)
            .chain(&statement_effects),
    );
    let mut check_effect =
        |effects: &ModuleEffects, pos: &Pos, initialized: &HashSet<String>, direct: &str| {
            let reads = match scan.resolve(effects, &summaries) {
                Ok(reads) => reads,
                Err(message) => {
                    diagnostics.push(diagnostic(message.site, message.message, pos.clone()));
                    return;
                }
            };
            let violation = reads
                .accesses
                .iter()
                .filter(|(binding, _)| !initialized.contains(*binding))
                .filter_map(|(binding, &route)| {
                    bindings.get(binding).map(|&index| (index, binding, route))
                })
                .min_by_key(|&(index, _, _)| index);
            let Some((_, binding, route_index)) = violation else {
                return;
            };
            let path = reads.route(route_index);
            let route = if path.is_empty() {
                direct.to_string()
            } else {
                let path = path
                    .iter()
                    .map(|step| {
                        if *step == "[indirect call]" {
                            "an indirect call".to_string()
                        } else if *step == "[lambda]" {
                            "a lambda".to_string()
                        } else {
                            format!("`{}`", label(step))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" -> ");
                format!("through {path}")
            };
            let diagnostic = diagnostic(
                if path.is_empty() {
                    RejectionSite::InitializerDirectRead
                } else {
                    RejectionSite::InitializerRouteRead
                },
                format!(
                    "`{}` is accessed before its declaration, {route}",
                    label(binding)
                ),
                pos.clone(),
            );
            diagnostics.push(diagnostic);
        };
    // compiler.md §137 rules 5 and 5a: each file checks its source order.
    for &file in file_order {
        let Some(segment) = &file_segments[file] else {
            continue;
        };
        let statements = statement_effects[segment.top_level.clone()]
            .iter()
            .map(Some)
            .chain(std::iter::once(None));
        for (offset, effects) in statements.enumerate() {
            let statement_index = segment.top_level.start + offset;
            for &global_index in &segment.globals {
                let global = &checker.globals[global_index];
                if global.initializer_index != statement_index {
                    continue;
                }
                {
                    let init = &global.init;
                    check_effect(
                        &global_effects[global_index],
                        &init.pos,
                        &initialized,
                        "directly from this initializer",
                    );
                }
                initialized.insert(global.symbol.full_text().to_string());
            }
            if let Some(effects) = effects {
                let statement = &checker.top_level[statement_index];
                let pos = init_order::statement_pos(statement)
                    .cloned()
                    .unwrap_or_else(|| Pos::new(&checker.prog.files[file].name, 1, 1));
                check_effect(
                    effects,
                    &pos,
                    &initialized,
                    "directly from this top-level statement",
                );
            }
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_lambda_defaults_follow_module_initialization_routes() {
        for (source, expected) in [
            (
                r#"class Cfg { name: string = "cfg"; }
const show = (k: i32, c: Cfg = DEFAULT): string => `${c.name}${k}`;
const banner: string = show(1);
const DEFAULT: Cfg = new Cfg();
export function main(): void { print(banner); }"#,
                "`DEFAULT` is accessed before its declaration, through `show (default of c)`",
            ),
            (
                r#"const top = (k: i32, s: string = LATER): string => `${s}${k}`;
const banner: string = top(1);
const LATER: string = "later";
export function main(): void { print(banner); }"#,
                "`LATER` is accessed before its declaration, through `top (default of s)`",
            ),
            (
                r#"const top = (k: i32, s: string = LATER): string => `${s}${k}`;
function show(s: string = top(1)): string { return s; }
const banner: string = show();
const LATER: string = "later";
export function main(): void { print(banner); }"#,
                "`LATER` is accessed before its declaration, through `show (default of s)` -> `top (default of s)`",
            ),
            (
                r#"const r = (n: i32, s: string = LATER): string => {
    if (n > 0) return r(n - 1);
    return s;
};
const banner: string = r(1, "x");
const LATER: string = "later";
export function main(): void { print(banner); }"#,
                "`LATER` is accessed before its declaration, through an indirect call -> `r (default of s)`",
            ),
            (
                r#"function start(): string {
    const r = (n: i32, s: string = LATER): string => {
        if (n > 0) return r(n - 1);
        return s;
    };
    return r(1, "x");
}
const banner: string = start();
const LATER: string = "later";
export function main(): void { print(banner); }"#,
                "`LATER` is accessed before its declaration, through `start` -> an indirect call -> `r (default of s)`",
            ),
        ] {
            let errors = crate::check_program(&[crate::SourceFile::new("defaults.ts", source)])
                .expect_err("the default reads a later global");
            assert_eq!(errors.len(), 1, "{source}: {errors:?}");
            assert_eq!(errors[0].code, crate::RuleCode::S100);
            assert_eq!(errors[0].message, expected);
        }
    }

    #[test]
    fn passed_lambda_defaults_do_not_read_later_globals() {
        crate::check_program(&[crate::SourceFile::new(
            "defaults.ts",
            r#"
const top = (k: i32, s: string = LATER): string => s;
const banner: string = top(1, "passed");
const LATER: string = "later";
export function main(): void { print(banner); }
"#,
        )])
        .expect("the call does not evaluate the default");
    }

    #[test]
    fn duplicate_bindings_keep_the_first_declaration_order() {
        let diagnostics = crate::check_program(&[crate::SourceFile::entry(
            "main.ts",
            "const first: i32 = second + third;\n\
             const third: i32 = 1;\n\
             const second: i32 = 2;\n\
             const third: i32 = 3;\n\
             export function main(): void {}",
        )])
        .expect_err("duplicate declarations must fail");
        assert_eq!(
            diagnostics[0].message,
            "`third (main.ts)` is accessed before its declaration, directly from this initializer"
        );
    }

    #[test]
    fn unresolved_method_routes_follow_only_made_values() {
        let classes = [crate::check_program(&[crate::SourceFile::entry(
            "main.ts",
            "class A {} export function main(): void {}",
        )])
        .unwrap()
        .classes
        .into_iter()
        .find(|class| class.name == "A")
        .unwrap()];
        for (ty, definitions) in [
            (Type::I32, &[][..]),
            (Type::Class(ClassId(99)), &classes[..]),
            (Type::Class(ClassId(0)), &classes[..]),
        ] {
            let receiver = hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: hir::ExprKind::Local("receiver".to_string(), ty.clone(), false),
                ty,
                pos: Pos::new("main.ts", 1, 1),
            };
            let mut scanner = ModuleEffectScanner::new(definitions);
            scanner.method_call(&receiver, &hir::Symbol::from_full_text("missing"));
            assert!(!scanner.effects.indirect.is_empty());
            assert!(resolved_with_value(&scanner.effects, false).is_empty());
            assert_eq!(
                resolved_with_value(&scanner.effects, true).get("later"),
                Some(&vec!["[indirect call]".to_string()])
            );
        }
    }

    #[test]
    fn builtin_methods_only_step_generators_indirectly() {
        for (ty, name) in [
            (Type::Array(Box::new(Type::I32)), "push"),
            (Type::Array(Box::new(Type::I32)), "pop"),
            (Type::Str, "slice"),
            (Type::Generator(Box::new(Type::I32)), "next"),
        ] {
            let receiver = hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: hir::ExprKind::Local("receiver".to_string(), ty.clone(), false),
                ty,
                pos: Pos::new("main.ts", 1, 1),
            };
            let mut scanner = ModuleEffectScanner::new(&[]);
            scanner.callee(
                &hir::Callee::Method {
                    recv: Box::new(receiver),
                    name: hir::Symbol::from_full_text(name),
                },
                &[],
            );
            assert_eq!(
                !scanner.effects.indirect.is_empty(),
                name == "next",
                "{name}"
            );
        }
    }

    fn resolved_with_value(effects: &ModuleEffects, made: bool) -> BTreeMap<String, Vec<String>> {
        let mut scanner = ModuleEffectScanner::new(&[]);
        scanner.effects = effects.clone();
        if made {
            let module = crate::check_program(&[crate::SourceFile::entry(
                "main.ts", "class Box { v: i32 = 1; } const stored = (): i32 => later.v; const later: Box = new Box(); export function main(): void {}",
            )]).expect("the uncalled value reads no initializer");
            scanner.expr(
                &module
                    .globals
                    .iter()
                    .find(|g| g.name == "stored")
                    .unwrap()
                    .init,
            );
        }
        let summaries = std::mem::take(&mut scanner.effects.lambdas);
        let reads = ModuleRouteScan::default()
            .resolve(&scanner.effects, &summaries)
            .expect("valid summaries");
        reads
            .accesses
            .iter()
            .map(|(name, &index)| {
                (
                    source_name(name),
                    reads.route(index).into_iter().map(str::to_string).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn recorded_call_without_summary_follows_only_made_values() {
        let effects = ModuleEffects {
            calls: vec![(
                ModuleFunction::Free(hir::Symbol::from_full_text("missing")),
                "missing".to_string(),
            )],
            ..ModuleEffects::default()
        };
        assert!(resolved_with_value(&effects, false).is_empty());
        let resolved = resolved_with_value(&effects, true);
        assert_eq!(resolved.len(), 1);
        assert_eq!(
            resolved.get("later"),
            Some(&vec!["[indirect call]".to_string()])
        );
    }
    #[test]
    fn a_missing_descriptor_class_is_an_indirect_call() {
        let mut scanner = ModuleEffectScanner::new(&[]);
        scanner.expr(&hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: hir::ExprKind::DescriptorLit {
                class: ClassId(99),
                fields: Vec::new(),
            },
            ty: Type::Class(ClassId(99)),
            pos: Pos::new("main.ts", 1, 1),
        });
        assert!(!scanner.effects.indirect.is_empty());
        assert!(resolved_with_value(&scanner.effects, false).is_empty());
        assert_eq!(
            resolved_with_value(&scanner.effects, true).get("later"),
            Some(&vec!["[indirect call]".to_string()])
        );
    }
    #[test]
    fn twelve_callbacks_visit_each_unit_once_per_item() {
        let mut source = "const values: i32[] = [1]; function leaf(): i32 { return 1; } const stored: () => i32 = leaf;".to_string();
        for index in 0..12 {
            source.push_str(&format!("const cb{index}: () => i32 = (): i32 => {{ values.filter((v: i32): boolean => v > 0); return stored(); }};"));
        }
        source.push_str("const first: i32 = cb0(); export function main(): void {}");
        fn visits(source: &str) -> usize {
            let module = crate::check_program(&[crate::SourceFile::entry("main.ts", source)])
                .expect("callbacks read only initialized globals");
            let mut summaries = HashMap::new();
            for function in &module.functions {
                insert_module_summary(
                    ModuleFunction::Free(function.symbol.clone()),
                    ModuleEffectScanner::new(&module.classes).function(function),
                    &mut summaries,
                );
            }
            let mut scan = ModuleRouteScan::default();
            for global in &module.globals {
                if !global.mutable {
                    scan.flow.globals.insert(
                        global.symbol.clone(),
                        ModuleEffectScanner::new(&module.classes).values(&global.init),
                    );
                }
            }
            let mut pops = 0;
            for global in &module.globals {
                let mut scanner = ModuleEffectScanner::new(&module.classes);
                scanner.expr(&global.init);
                summaries.extend(std::mem::take(&mut scanner.effects.lambdas));
                let reads = scan
                    .resolve(&scanner.effects, &summaries)
                    .expect("valid summaries");
                assert!(
                    reads.routes.len() <= reads.queue_pops + 1,
                    "one link per pop and at most one indirect link"
                );
                for (index, route) in reads.routes.iter().enumerate() {
                    assert!(
                        route.parent.is_none_or(|parent| parent < index),
                        "parents precede children"
                    );
                }
                pops += reads.queue_pops;
            }
            pops
        }
        assert_eq!(
            visits(&source),
            18,
            "fifteen roots and three followed units"
        );
        assert_eq!(
            visits(&source.replace("cb0()", "cb0() + cb0()")),
            18,
            "a second call does not visit a unit twice"
        );
        assert_eq!(
            visits(&source.replace("cb0()", "cb0() + cb11()")),
            20,
            "a different callee adds its body and its callback"
        );
    }

    #[test]
    fn a_made_unit_without_a_summary_returns_an_error() {
        let member = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: hir::ExprKind::LambdaMember(hir::LambdaId(99)),
            ty: Type::Func(Box::new(crate::types::FuncType {
                params: vec![],
                ret: Type::I32,
                callback_typedef: None,
            })),
            pos: Pos::new("main.ts", 1, 1),
        };
        let call = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: hir::ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: hir::Callee::Value(Box::new(member)),
                args: vec![],
            },
            ty: Type::I32,
            pos: Pos::new("main.ts", 1, 1),
        };
        let mut scanner = ModuleEffectScanner::new(&[]);
        scanner.expr(&call);
        let mut scan = ModuleRouteScan::default();
        let effects = scanner.effects;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            scan.resolve(&effects, &HashMap::new())
        }));
        assert_eq!(
            result.expect("the scan must not panic"),
            Err(RejectionFailure::new(
                RejectionSite::InitializerMissingSummary,
                "internal error: made function value has no summary".to_string()
            ))
        );
    }
    #[test]
    fn non_known_call_counts_classify_all_call_sources() {
        fn count(extra: &str) -> usize {
            let source = format!("function invoke(h: () => void, k: string): void {{ h(); }} const retained = (): void => {{}}; const m: Map<string, () => void> = new Map<string, () => void>(); m.set(\"value\", retained); invoke(retained, \"direct\"); {extra} export function main(): void {{}}");
            let module = crate::check_program(&[crate::SourceFile::entry("main.ts", source)])
                .expect("each callback reads only initialized state");
            let unit = ModuleFunction::Free(
                module
                    .functions
                    .iter()
                    .find(|f| f.name == "invoke")
                    .unwrap()
                    .symbol
                    .clone(),
            );
            let mut summaries = HashMap::new();
            for function in &module.functions {
                insert_module_summary(
                    ModuleFunction::Free(function.symbol.clone()),
                    ModuleEffectScanner::new(&module.classes).function(function),
                    &mut summaries,
                );
            }
            let mut roots = Vec::new();
            let mut scan = ModuleRouteScan::default();
            for global in &module.globals {
                let mut scanner = ModuleEffectScanner::new(&module.classes);
                scanner.expr_use(&global.init, global.mutable);
                summaries.extend(std::mem::take(&mut scanner.effects.lambdas));
                if !global.mutable {
                    scan.flow
                        .globals
                        .insert(global.symbol.clone(), scanner.values(&global.init));
                }
                roots.push(scanner.effects);
            }
            for statement in &module.top_level {
                let mut scanner = ModuleEffectScanner::new(&module.classes);
                scanner.stmt(statement);
                summaries.extend(std::mem::take(&mut scanner.effects.lambdas));
                roots.push(scanner.effects);
            }
            scan.flow.preload_escapes(summaries.values().chain(&roots));
            for root in &roots {
                scan.resolve(root, &summaries).expect("complete summaries");
            }
            scan.flow.solve(&summaries);
            scan.flow.non_known_call_count(&unit)
        }
        assert_eq!(count(""), 0, "direct inputs are complete");
        assert_eq!(count("m.forEach(invoke);"), 1, "one implicit caller");
        assert_eq!(
            count("m.forEach(invoke); m.forEach(invoke);"),
            2,
            "each call site counts once across the fixed point"
        );
        assert_eq!(
            count("const saved: ((h: () => void, k: string) => void)[] = [invoke];"),
            1,
            "an escape is a non-known caller"
        );
        assert_eq!(
            count("let dynamic = invoke; dynamic(retained, \"unknown\");"),
            2,
            "an escape and an unknown call are two sources"
        );
    }
}

#[cfg(test)]
mod chain_cost;

mod scanner;
