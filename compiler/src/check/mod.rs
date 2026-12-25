//! The semantic checker: enforces the collision rules (C1–C8) and the
//! Q-register resolutions, and produces the typed HIR.
//!
//! Structure: pass A collects top-level names per file and resolves
//! imports; pass B resolves declared signatures and class shapes; pass C
//! checks bodies in source order and builds the HIR. Generic
//! declarations are registered as templates in pass A/B and
//! monomorphized on first use (`identity<i32>`, `Box<f64>`).

use crate::check::rejection::{diagnostic, RejectionSite};
mod assignment_flow;
#[cfg(test)]
mod assignment_narrowing;
pub(crate) mod diagnostic_text;
mod element_receiver;
#[cfg(test)]
mod element_receiver_tests;
mod file_module;
mod host_entries;
mod identity;
mod init_effects;
mod init_order;
mod member_modifiers;
#[cfg(test)]
mod member_modifiers_tests;
pub(crate) mod rejection;
mod rejection_examples;
#[cfg(test)]
mod rejection_fact_tests;
mod rejection_facts;
mod rejection_forms;
#[cfg(test)]
mod rejection_programs;
#[cfg(test)]
mod rejection_regressions;
#[cfg(test)]
mod rejection_total;
pub(crate) use crate::hir::source_name;
pub(crate) use container_argument::ContainerSlot;
use init_effects::module_initializer_diagnostics;
mod async_origins;
use async_origins::{AsyncOrigin, AsyncOrigins};
mod bindings;
mod bodies;
#[cfg(test)]
mod body_check_cost;
mod capture;
mod class_shape;
pub(crate) mod constant_value;
mod constraint_call;
mod container_argument;
mod declarations;
mod deferred_body;
pub(crate) mod exception;
mod exports;
mod expr;
pub(crate) mod fallthrough;
mod field_initializer;
mod foreign_read;
mod function_value;
mod generics;
mod inference;
mod initializer;
mod initializer_finish;
mod interface;
mod lambda_group;
mod receiver_capture;
#[cfg(test)]
mod receiver_capture_tests;
mod result_dependency;
use initializer::{DeferredExpression, Initializer, TypeState};
mod instance_chain;
use instance_chain::InstanceArguments;
mod finally_narrowing;
mod json;
mod layout;
mod local_errors;
mod lookup;
mod loop_flow;
mod loop_narrowing_note;
mod mirror_constant;
mod mirror_provenance;
mod namespace_import;
mod narrowing;
mod narrowing_fact;
#[cfg(test)]
mod non_null_stores;
mod null_exits;
mod nullable_alias;
#[cfg(test)]
mod nullable_alias_tests;
#[cfg(test)]
mod static_readonly_tests;
mod transaction;
use narrowing_fact::{FactSet, NarrowingFact};
mod opaque;
pub(crate) mod optional_parameter;
#[cfg(test)]
mod optional_parameter_tests;
pub(crate) use optional_parameter::{presence_name, presence_parameter, OptionalPlace};
mod pipeline;
pub(crate) use pipeline::run;
mod literal_operand;
#[cfg(test)]
mod literal_operand_tests;
mod path_store;
pub(crate) mod pattern;
mod signatures;
mod snapshot;
mod source_alias;
mod staying;
mod string_operand;
mod write_position;
use snapshot::Shared;
mod async_return;
mod stmt;
mod top_level_facts;
mod type_rules;
mod tyres;
mod undefined_spelling;
mod using_scope;

#[cfg(test)]
pub(crate) use expr::{take_classified_places, PlaceKind};

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use oxc_allocator::CloneIn;
use oxc_ast::ast;
use oxc_span::GetSpan;

use crate::diag::{Diagnostic, Pos, RuleCode};
use crate::hir;
use crate::parse::ParsedProgram;
use crate::provenance;
use crate::types::{ClassId, EnumId, StringAliasId, Type};
use crate::CheckOptions;

/// The key that the poison lists hold for `specifier` in the file named
/// `importer` (compiler.md §354 rule 7). A relative specifier resolves
/// against the importer. Any other specifier names no file (rule 3), and its
/// poison key is the specifier normalized by rule 1, as for an option entry.
fn poison_key(importer: &str, specifier: &str) -> String {
    crate::resolve_module_specifier(importer, specifier)
        .unwrap_or_else(|| crate::module_key(specifier))
}

// Declaration names belong to oxc function and class nodes (compiler.md §341 rule 5).
trait DeclarationName {
    fn declaration_name(&self) -> &str;
    fn declaration_name_span(&self) -> oxc_span::Span;
}
impl DeclarationName for ast::Function<'_> {
    fn declaration_name(&self) -> &str {
        self.id.as_ref().map_or("", |id| id.name.as_str())
    }
    fn declaration_name_span(&self) -> oxc_span::Span {
        self.id
            .as_ref()
            .map_or(oxc_span::Span::new(0, 0), |id| id.span)
    }
}
impl DeclarationName for ast::Class<'_> {
    fn declaration_name(&self) -> &str {
        self.id.as_ref().map_or("", |id| id.name.as_str())
    }
    fn declaration_name_span(&self) -> oxc_span::Span {
        self.id
            .as_ref()
            .map_or(oxc_span::Span::new(0, 0), |id| id.span)
    }
}

/// Reads either an ordinary argument or the expression of a spread argument.
fn argument_expression<'s, 'a>(argument: &'s ast::Argument<'a>) -> &'s ast::Expression<'a> {
    match argument {
        ast::Argument::SpreadElement(spread) => &spread.argument,
        expression => expression.to_expression(),
    }
}

fn array_element_expression<'s, 'a>(
    element: &'s ast::ArrayExpressionElement<'a>,
) -> Option<&'s ast::Expression<'a>> {
    match element {
        ast::ArrayExpressionElement::Elision(_) => None,
        ast::ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
        expression => Some(expression.to_expression()),
    }
}

/// The ordinary parameters, including the explicitly named `this` parameter (compiler.md §341 rule 5).
fn function_parameters<'a>(
    function: &ast::Function<'_>,
    allocator: &'a oxc_allocator::Allocator,
) -> oxc_allocator::Vec<'a, ast::FormalParameter<'a>> {
    formal_parameters(function.this_param.as_deref(), &function.params, allocator)
}

fn formal_parameters<'a>(
    this_param: Option<&ast::TSThisParameter<'_>>,
    source: &ast::FormalParameters<'_>,
    allocator: &'a oxc_allocator::Allocator,
) -> oxc_allocator::Vec<'a, ast::FormalParameter<'a>> {
    let builder = oxc_ast::builder::AstBuilder::new(allocator);
    let mut parameters = oxc_allocator::Vec::new_in(&allocator);
    if let Some(this) = this_param {
        parameters.push(ast::FormalParameter::new(
            this.span,
            oxc_allocator::Vec::new_in(&allocator),
            ast::BindingPattern::BindingIdentifier(ast::BindingIdentifier::boxed(
                this.this_span,
                "this",
                &builder,
            )),
            this.type_annotation.clone_in(allocator),
            None,
            false,
            None,
            false,
            false,
            &builder,
        ));
    }
    parameters.extend(
        source
            .items
            .iter()
            .map(|parameter| parameter.clone_in(allocator)),
    );
    parameters
}

fn function_parameter_count(function: &ast::Function<'_>) -> usize {
    function.params.items.len()
        + usize::from(function.params.rest.is_some())
        + usize::from(function.this_param.is_some())
}

fn module_decl<'b, 'a>(item: &'b ast::Statement<'a>) -> Option<&'b ast::Declaration<'a>> {
    match item {
        ast::Statement::ExportDeclaration(export) => Some(&export.declaration),
        item => item.as_declaration(),
    }
}

fn parameter_name_from_pat<'b>(pat: &'b ast::BindingPattern<'_>) -> Option<&'b str> {
    match pat {
        ast::BindingPattern::BindingIdentifier(binding) => Some(binding.name.as_str()),
        ast::BindingPattern::AssignmentPattern(assign) => parameter_name_from_pat(&assign.left),
        _ => None,
    }
}

fn type_reference_name<'b>(ty: Option<&'b ast::TSType<'_>>) -> Option<&'b str> {
    let ast::TSType::TSTypeReference(reference) = ty? else {
        return None;
    };
    let ast::TSTypeName::IdentifierReference(ident) = &reference.type_name else {
        return None;
    };
    Some(ident.name.as_str())
}

fn is_dispose_method_key(key: &ast::PropertyKey<'_>) -> bool {
    let Some(expression) = key.as_expression() else {
        return false;
    };
    let mut expression = expression;
    while let ast::Expression::ParenthesizedExpression(paren) = expression {
        expression = &paren.expression;
    }
    let ast::Expression::StaticMemberExpression(member) = expression else {
        return false;
    };
    let ast::Expression::Identifier(symbol) = &member.object else {
        return false;
    };
    symbol.name == "Symbol" && member.property.name == "dispose"
}

/// The declaration-ordered string literal members of Q32.
fn string_alias_members(ty: &ast::TSType<'_>) -> Option<Vec<String>> {
    let ast::TSType::TSUnionType(union) = ty else {
        return None;
    };
    if union.types.len() < 2 {
        return None;
    }
    union
        .types
        .iter()
        .map(|member| match member {
            ast::TSType::TSLiteralType(literal) => match &literal.literal {
                ast::TSLiteral::StringLiteral(value) => Some(value.value.to_string()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The object mapping in a wire-mapped alias (compiler.md §50).
fn wire_alias_literal<'b, 'a>(ty: &'b ast::TSType<'a>) -> Option<&'b ast::TSTypeLiteral<'a>> {
    let ast::TSType::TSTypeReference(reference) = ty else {
        return None;
    };
    let ast::TSTypeName::IdentifierReference(name) = &reference.type_name else {
        return None;
    };
    if name.name != "CEnum" {
        return None;
    }
    let arguments = reference.type_arguments.as_ref()?;
    if arguments.params.len() != 1 {
        return None;
    }
    let ast::TSType::TSTypeLiteral(literal) = &arguments.params[0] else {
        return None;
    };
    Some(literal)
}

/// Reads one parser-accepted integer spelling exactly, applying the folded
/// unary sign before returning its mathematical value (§56.1).
fn parse_integer_spelling(raw: &str, negate: bool) -> Option<i128> {
    let (radix, digits) =
        if let Some(digits) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
            (16, digits)
        } else if let Some(digits) = raw.strip_prefix("0b").or_else(|| raw.strip_prefix("0B")) {
            (2, digits)
        } else if let Some(digits) = raw.strip_prefix("0o").or_else(|| raw.strip_prefix("0O")) {
            (8, digits)
        } else {
            (10, raw)
        };
    let digits: String = digits.chars().filter(|c| *c != '_').collect();
    let magnitude = u128::from_str_radix(&digits, radix).ok()?;
    let magnitude = i128::try_from(magnitude).ok()?;
    if negate {
        magnitude.checked_neg()
    } else {
        Some(magnitude)
    }
}

/// One declared parameter in a signature.
#[derive(Debug, Clone)]
pub(crate) struct ParamSig<'p> {
    /// True when a source annotation names no type parameter.
    pub annotated: bool,
    pub name: String,
    pub state: TypeState,
    pub initializer: Option<Initializer<'p>>,
    /// An optional declaration under compiler.md §416 rules 1 and 2 and §415.
    pub optional: bool,
    pub has_default: bool,
}

impl<'p> ParamSig<'p> {
    pub(crate) fn ty(&self) -> &Type {
        self.state.ty()
    }
    fn positional(ty: Type) -> Self {
        Self {
            annotated: false,
            name: String::new(),
            state: TypeState::decided(ty),
            initializer: None,
            optional: false,
            has_default: false,
        }
    }
}

/// A resolved function signature.
#[derive(Debug, Clone)]
pub(crate) struct FnSig<'p> {
    /// The cached result pattern before caller substitution (compiler.md §335 rule 1b).
    pub result_template: Option<Type>,
    /// True when the source signature declares type parameters.
    pub generic: bool,
    pub params: Vec<ParamSig<'p>>,
    /// Return type; `Generator<Y>` for generators once the yield type is
    /// inferred from the body.
    pub ret: Type,
    pub is_generator: bool,
    /// True for a Q34 poll-driven async function. `ret` is the fulfilled
    /// type inside the required source-level `Promise<ret>` annotation.
    pub is_async: bool,
    /// True once a generator's yield type has been inferred (generators
    /// are checked in source order; a call before that point is
    /// rejected).
    pub yield_known: bool,
}

/// Checker-side class information (the HIR `ClassDef` holds the fields;
/// this holds callable signatures).
#[derive(Debug, Clone, Default)]
pub(crate) struct ClassSig<'p> {
    pub ctor: Option<Vec<ParamSig<'p>>>,
    modifiers: member_modifiers::ClassModifiers,
    pub methods: HashMap<String, FnSig<'p>>,
    pub static_methods: HashMap<String, FnSig<'p>>,
    pub static_fields: HashMap<String, GlobalSig<'p>>,
    pub fields: HashMap<String, GlobalSig<'p>>,
    /// Generic instance methods, by declared name (§82.4). A template
    /// never reaches the HIR; each call instantiates one method.
    pub generic_methods: HashMap<String, GenericMethod<'p>>,
    /// Generic static methods, by declared name (§82.4).
    pub static_generic_methods: HashMap<String, GenericMethod<'p>>,
    member_namespace: HashMap<String, ClassMemberNamespaceEntry>,
    static_member_namespace: HashMap<String, ClassMemberNamespaceEntry>,
}

impl<'p> ClassSig<'p> {
    fn has_member(&self, name: &str) -> bool {
        self.member_namespace.contains_key(name)
    }

    fn has_accessor(&self, name: &str) -> bool {
        matches!(
            self.member_namespace.get(name),
            Some(ClassMemberNamespaceEntry::Accessor { .. })
        )
    }

    fn has_read_accessor(&self, name: &str) -> bool {
        matches!(
            self.member_namespace.get(name),
            Some(ClassMemberNamespaceEntry::Accessor { read: true, .. })
        )
    }

    fn has_static_accessor(&self, name: &str) -> bool {
        matches!(
            self.static_member_namespace.get(name),
            Some(ClassMemberNamespaceEntry::Accessor { .. })
        )
    }

    fn has_static_read_accessor(&self, name: &str) -> bool {
        matches!(
            self.static_member_namespace.get(name),
            Some(ClassMemberNamespaceEntry::Accessor { read: true, .. })
        )
    }

    fn has_static_member(&self, name: &str) -> bool {
        self.static_member_namespace.contains_key(name)
    }

    /// True when the class declares a generic method of this name in the
    /// namespace that `is_static` selects (§82.4).
    pub(crate) fn has_generic_method(&self, name: &str, is_static: bool) -> bool {
        if is_static {
            self.static_generic_methods.contains_key(name)
        } else {
            self.generic_methods.contains_key(name)
        }
    }

    pub(crate) fn generic_method_is_rejected(&self, name: &str, is_static: bool) -> bool {
        let template = if is_static {
            self.static_generic_methods.get(name)
        } else {
            self.generic_methods.get(name)
        };
        template.is_some_and(|template| template.rejected)
    }
}

#[derive(Debug, Clone, Copy)]
enum ClassMemberNamespaceEntry {
    Field,
    Method { has_body: bool },
    Accessor { read: bool, write: bool },
}

#[derive(Debug, Clone, Copy)]
enum ClassMemberDeclaration {
    Field,
    Method { has_body: bool },
    ReadAccessor,
    WriteAccessor,
}

fn static_member_symbol(id: ClassId, class: &str, member: &str) -> String {
    format!("[[identity:class:{}]]{class}.{member}", id.0)
}

/// A module-level variable's declared shape.
#[derive(Debug, Clone)]
pub(crate) struct GlobalSig<'p> {
    pub annotated: bool,
    pub named_lambda: bool,
    pub lambda_defaults: Option<hir::LambdaDefaults>,
    pub function_value_required: Option<usize>,
    pub state: TypeState,
    pub initializer: Option<Initializer<'p>>,
    pub mutable: bool,
}

impl<'p> GlobalSig<'p> {
    pub(crate) fn ty(&self) -> &Type {
        self.state.ty()
    }
}

/// A generic function template awaiting monomorphization.
#[derive(Debug, Clone)]
pub(crate) struct GenericFn<'p> {
    pub file: usize,
    pub type_params: Vec<String>,
    pub function: Rc<ast::Function<'p>>,
    pub rejected: bool,
}

/// A generic method template awaiting monomorphization (§82.4).
#[derive(Debug, Clone)]
pub(crate) struct GenericMethod<'p> {
    pub file: usize,
    pub type_params: Vec<String>,
    pub function: Rc<ast::Function<'p>>,
    pub rejected: bool,
}

impl<'p> GenericMethod<'p> {
    fn rejected(
        file: usize,
        function: &ast::Function<'_>,
        allocator: &'p oxc_allocator::Allocator,
    ) -> Option<Self> {
        let declaration = function.type_parameters.as_ref()?;
        Some(Self {
            file,
            type_params: declaration
                .params
                .iter()
                .map(|parameter| parameter.name.name.to_string())
                .collect(),
            function: Rc::new(function.clone_in(allocator)),
            rejected: true,
        })
    }
}

/// A generic class template awaiting monomorphization.
#[derive(Debug, Clone)]
pub(crate) struct GenericClass<'p> {
    pub file: usize,
    pub is_value: bool,
    pub is_descriptor: bool,
    /// The template's `declare` keyword. compiler.md §108.1 rule 3: an
    /// instance inherits the template's ambient status.
    pub declared: bool,
    pub alignment_override: Option<hir::AlignmentOverride>,
    pub type_params: Vec<String>,
    pub has_static_member: bool,
    /// Rejected method templates, partitioned by the static namespace flag.
    pub rejected_generic_methods: HashMap<(Option<String>, bool), GenericMethod<'p>>,
    pub class: Rc<ast::Class<'p>>,
    pub pos: Pos,
}

/// What a top-level name refers to inside one file's scope.
#[derive(Debug, Clone)]
pub(crate) enum ScopeItem {
    /// A named file-module member; true selects writeFile.
    StandardFile(bool),
    /// A named `subscript:text` function (compiler.md §193).
    StandardText(crate::hir::StrFn),
    Poisoned,
    /// A static qualifier with its source module identity and import spelling.
    Namespace {
        /// A missing or rejected source keeps its member uses poisoned.
        module: Option<usize>,
        source: String,
    },
    Func(String),
    GenericFunc(String),
    Class(ClassId),
    GenericClass(String),
    /// A type-only interface (compiler.md §208), an index into
    /// [`Checker::interfaces`].
    Interface(usize),
    Enum(EnumId),
    StringAlias(StringAliasId),
    TypeAlias(Type),
    /// A module-level transparent alias (compiler.md §202), an index
    /// into [`Checker::source_aliases`]. A lookup reads its resolved item.
    SourceAlias(usize),
    Global(String),
    /// A foreign C-ABI function declared by an ambient mirror (§12.2);
    /// callable but not usable as a value.
    Foreign(String),
}

/// A top-level scope entry retains its import status (compiler.md §127)
/// and whether a type-only import bound it (compiler.md §134).
#[derive(Debug, Clone)]
pub(crate) struct ScopeBinding {
    pub item: ScopeItem,
    pub imported: bool,
    /// The binding names a type only; a value use of it is S100.
    pub type_only: bool,
}

/// A local binding inside a function body.
#[derive(Debug, Clone)]
pub(crate) struct Local {
    /// Required arguments in the inferred TypeScript function type (§164).
    pub function_value_required: Option<usize>,
    /// True when a source annotation names no type parameter.
    pub annotated: bool,
    pub ty: Type,
    pub mutable: bool,
    /// Async-handle creation obligations reachable through this value.
    pub async_origins: AsyncOrigins,
    /// True for a catch binding. Before a narrowing test it has two legal
    /// uses: the left operand of `instanceof` and the operand of `throw`
    /// (compiler.md §115.3 rule 4).
    pub caught: bool,
    /// The assignment fact of a parameter or a `let` binding. A lambda
    /// captures an unassigned binding as it captures a `const` local
    /// (compiler.md §371 rules 1 and 3). The fact holds each write site,
    /// with each path store of a value type binding (compiler.md §376
    /// rules 2 and 13).
    pub assignment: crate::parse::assignment::BindingAssignment,
}

/// One lexical scope. `fn_boundary` marks the start of a lambda body:
/// lookups that cross it are captures.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scope<'p> {
    /// Source parameter names select the form-specific example (§312 rule 1).
    pub parameter_names: Shared<HashSet<String>>,
    /// The optional parameters that this scope declares (compiler.md §406 rule 1).
    pub optional_parameters: Shared<HashSet<String>>,
    pub reference_optional_parameters: Shared<HashSet<String>>,
    /// The running lambda binding and its decided signature (§284).
    pub self_call: Option<(
        String,
        hir::LambdaId,
        crate::types::FuncType,
        bool,
        Option<hir::LambdaDefaults>,
    )>,
    /// Bindings with the inferred null type (compiler.md §398 rule 1).
    pub inferred_null: HashMap<String, (String, narrowing_fact::NullSource)>,
    pub result_sources: HashMap<String, Option<Vec<(oxc_span::Span, bool)>>>,
    pub lambda_groups: HashMap<oxc_span::Span, Vec<lambda_group::Member<'p>>>,
    pub group_members: HashMap<String, lambda_group::Member<'p>>,
    pub named_lambdas: Shared<HashMap<String, hir::LambdaDefaults>>,
    /// Defaults retained by inferred const aliases (compiler.md §320 rules 1–3).
    pub adapter_defaults: Shared<HashMap<String, hir::Callee>>,
    pub vars: Shared<HashMap<String, Local>>,
    /// Source declaration identities for const index keys (§163).
    pub const_keys: Shared<HashMap<String, String>>,
    /// Literal initializers of local const bindings (§299 rule 2a).
    literal_operands: Shared<HashMap<String, literal_operand::LiteralOperand>>,
    /// Each local numeric literal `const` (compiler.md §367 rule 1, §370 rule 1).
    numeric_literals: Shared<HashMap<String, mirror_constant::LiteralConst>>,
    /// Prior own-value comparisons in this body (compiler.md §330 rule 3a).
    pub literal_tests: Shared<HashMap<String, u32>>,
    /// Prior case labels exempt equality only (compiler.md §330 rule 3a).
    pub literal_case_tests: Shared<HashMap<String, u32>>,
    /// Names whose apparent local types are the error type.
    pub rejected_local_names: Shared<std::collections::BTreeSet<String>>,
    /// Outer facts hidden by declarations in this scope.
    pub shadowed_narrowing: NarrowingFacts,
    /// C17 facts hidden by declarations in this scope.
    pub shadowed_ended_shared: NarrowingFacts,
    /// Names that declarations later in this scope own.
    pub pending: Shared<HashSet<String>>,
    /// Source positions distinguish later declarations from rejected earlier declarations (§308 rule 5).
    pub declaration_positions: Shared<HashMap<String, Pos>>,
    /// The first case that declares each name in a switch body.
    pub switch_declarations: Shared<HashMap<String, usize>>,
    /// Names that already have a duplicate-declaration diagnostic.
    pub duplicate_declarations: Shared<HashSet<String>>,
    /// The case that the checker currently checks.
    pub switch_case: Option<usize>,
    /// True when this scope contains one switch body.
    pub is_switch: bool,
    pub fn_boundary: bool,
    /// A direct declaration in the current statement list needs disposal.
    pub dispose_on_exit: bool,
}

impl<'p> Scope<'p> {
    /// Whether this scope owns a binding of `name`: a local, a name that a
    /// later declaration of the scope owns, or a name that a `switch` case
    /// declares.
    pub(crate) fn owns(&self, name: &str) -> bool {
        self.vars.contains_key(name)
            || self.pending.contains(name)
            || self.switch_declarations.contains_key(name)
    }
}

fn has_dispose_binding(statements: &[hir::Stmt]) -> bool {
    fn statement_has_dispose(statement: &hir::Stmt) -> bool {
        matches!(statement, hir::Stmt::Let { dispose: true, .. })
            || statement.children().into_iter().any(|child| match child {
                hir::HirChild::Expr(_) => false,
                hir::HirChild::Stmt(statement) => statement_has_dispose(statement),
            })
    }

    statements.iter().any(statement_has_dispose)
}

/// The field name when `statement` is a plain `this.<name> = value`
/// (compiler.md §108.1 rule 2: the assignment that satisfies the rule).
fn this_field_assignment(statement: &hir::Stmt) -> Option<&str> {
    let hir::Stmt::Expr(expression) = statement else {
        return None;
    };
    let hir::ExprKind::Assign {
        op: None, target, ..
    } = &expression.kind
    else {
        return None;
    };
    let hir::ExprKind::Field { obj, name } = &target.kind else {
        return None;
    };
    matches!(obj.kind, hir::ExprKind::This).then_some(name.as_str())
}

/// How one class field is spelled in the source (compiler.md §108.1).
#[derive(Debug, Clone, Default)]
struct FieldSpelling {
    /// A source `declare` field.
    declared: bool,
    /// An abstract field has no implementation.
    abstract_member: bool,
    /// The `!` definite-assignment assertion.
    definite: bool,
    /// The `?` optional marker.
    optional: bool,
    /// The declared type as the source writes it, `None` for a field
    /// with no type annotation.
    declared_type: Option<String>,
}

/// True when `statement` holds a `return` at any statement depth below
/// it (compiler.md §108.1 rule 2: such a statement can leave the
/// constructor). A lambda body is a separate function, so a `return`
/// inside one returns from the lambda and the walk stops there.
fn leaves_the_function(statement: &hir::Stmt) -> bool {
    fn child_leaves(node: hir::HirChild<'_>) -> bool {
        match node {
            hir::HirChild::Stmt(hir::Stmt::Return { .. }) => true,
            hir::HirChild::Stmt(statement) => statement.children().into_iter().any(child_leaves),
            hir::HirChild::Expr(expression) => {
                !matches!(expression.kind, hir::ExprKind::Lambda { .. })
                    && expression.children().into_iter().any(child_leaves)
            }
        }
    }

    child_leaves(hir::HirChild::Stmt(statement))
}

/// Collects every field name that a plain `this.<name> = value` writes
/// anywhere below `node`, at any nesting.
fn collect_this_field_assignments(node: hir::HirChild<'_>, names: &mut HashSet<String>) {
    let children = match node {
        hir::HirChild::Stmt(statement) => {
            if let Some(name) = this_field_assignment(statement) {
                names.insert(name.to_string());
            }
            statement.children()
        }
        hir::HirChild::Expr(expression) => {
            if let hir::ExprKind::Assign {
                op: None, target, ..
            } = &expression.kind
            {
                if let hir::ExprKind::Field { obj, name } = &target.kind {
                    if matches!(obj.kind, hir::ExprKind::This) {
                        names.insert(name.clone());
                    }
                }
            }
            expression.children()
        }
    };
    for child in children {
        collect_this_field_assignments(child, names);
    }
}

/// One `this` that compiler.md §108.4 rule 6 rejects.
#[derive(Debug)]
enum PrefixThis {
    /// Site A: a read `this.g` of a field that holds no value.
    Read(String),
    /// Site B: a method or an accessor call on `this`.
    Call,
    /// Site B: `this` as a value.
    Value,
}

/// Collects every `this` that compiler.md §108.4 rule 6 rejects below
/// `node`, at every statement and expression depth. `held` names the
/// fields that hold a value at the statement that carries `node`.
///
/// Two forms are legal. Form (a) is the target of `this.f = …`, so the
/// walk reads the value of such an assignment and leaves the target.
/// Form (b) is a read `this.g` of a field in `held`: an operand, a
/// member write `this.g.x = …`, a compound assignment, an increment, an
/// argument, and the receiver of `this.g.m()` all lower to that shape.
/// A lambda body runs only at a call; receiver_capture checks those calls.
fn prefix_this_violations(
    node: hir::HirChild<'_>,
    held: &HashSet<String>,
    out: &mut Vec<(Pos, PrefixThis)>,
) {
    let expression = match node {
        hir::HirChild::Stmt(statement) => {
            for child in statement.children() {
                prefix_this_violations(child, held, out);
            }
            return;
        }
        hir::HirChild::Expr(expression) => expression,
    };
    match &expression.kind {
        hir::ExprKind::Lambda { .. } => {}
        hir::ExprKind::Assign {
            op: None,
            target,
            value,
            ..
        } if matches!(&target.kind, hir::ExprKind::Field { obj, .. }
            if matches!(obj.kind, hir::ExprKind::This)) =>
        {
            prefix_this_violations(hir::HirChild::Expr(value), held, out);
        }
        hir::ExprKind::Field { obj, name } if matches!(obj.kind, hir::ExprKind::This) => {
            if !held.contains(name.as_str()) {
                out.push((obj.pos.clone(), PrefixThis::Read(name.clone())));
            }
        }
        hir::ExprKind::Call {
            callee: hir::Callee::Method { recv, .. },
            args,
            ..
        } if matches!(recv.kind, hir::ExprKind::This) => {
            out.push((recv.pos.clone(), PrefixThis::Call));
            for argument in args {
                prefix_this_violations(hir::HirChild::Expr(argument), held, out);
            }
        }
        hir::ExprKind::This => out.push((expression.pos.clone(), PrefixThis::Value)),
        _ => {
            for child in expression.children() {
                prefix_this_violations(child, held, out);
            }
        }
    }
}

/// One `this` that compiler.md §108.4 rule 6 rejects, with the rule-1
/// fields that hold no value at it.
#[derive(Debug)]
struct PrefixViolation {
    pos: Pos,
    kind: PrefixThis,
    /// The first rule-1 field that holds no value there.
    first_missing: String,
    /// The other rule-1 fields that hold no value there.
    other_missing: Vec<String>,
}

/// Moves every `this` that one statement of the prefix carries into
/// `collected`, beside the fields that hold no value at that statement.
fn record_prefix_violations(
    found: Vec<(Pos, PrefixThis)>,
    rule_one_fields: &[String],
    held: &HashSet<String>,
    collected: &mut Vec<PrefixViolation>,
) {
    if found.is_empty() {
        return;
    }
    let missing: Vec<String> = rule_one_fields
        .iter()
        .filter(|name| !held.contains(name.as_str()))
        .cloned()
        .collect();
    // If every rule-1 field holds a value here, the prefix ended before
    // this statement, and rule 6 does not reach the `this`.
    let Some((first, rest)) = missing.split_first() else {
        return;
    };
    for (pos, kind) in found {
        collected.push(PrefixViolation {
            pos,
            kind,
            first_missing: first.clone(),
            other_missing: rest.to_vec(),
        });
    }
}

/// The parts of a compiler.md §108.4 site B message that agree with the
/// count of the fields the message names.
struct NamedFields {
    /// The fields, as the subject of the clause.
    subject: String,
    /// The verb that agrees with the subject.
    verb: &'static str,
    /// The assignments the first spelling moves the use after.
    assignments: String,
    /// The second spelling, which gives each field an initializer.
    initializers: String,
}

/// Names the fields of a compiler.md §108.4 site B diagnostic. The list
/// is never empty: the prefix ends at the first statement after which
/// every rule-1 field holds a value.
fn field_list(first: &str, rest: &[String]) -> NamedFields {
    if rest.is_empty() {
        return NamedFields {
            subject: format!("field `{first}`"),
            verb: "holds",
            assignments: format!("the assignment of `{first}`"),
            initializers: format!("give `{first}` an initializer"),
        };
    }
    let listed = std::iter::once(first)
        .chain(rest.iter().map(String::as_str))
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    NamedFields {
        subject: format!("fields {listed}"),
        verb: "hold",
        assignments: format!("the assignments of {listed}"),
        initializers: format!("give {listed} initializers"),
    }
}

/// When the code of a frame runs, relative to the code around it
/// (compiler.md §241 rule 2). Each frame states it where it is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Evaluation {
    /// The code runs at once: a top-level initializer or statement, a
    /// static field initializer, or a lambda that is called at once.
    AtOnce,
    /// The code runs later: a function, a method, a getter, a setter, a
    /// constructor, an instance field initializer, a parameter default,
    /// or a lambda that is not called at once.
    Deferred,
}

/// One function (or lambda) frame.
#[derive(Debug, Clone)]
pub(crate) struct Frame {
    null_exits: null_exits::NullExits,
    pub ret: Type,
    /// The kind of the context that gives `ret` (compiler.md §249 rule 1).
    pub result_kind: crate::check::expr::ContextKind,
    pub is_generator: bool,
    pub is_async: bool,
    pub yield_ty: Option<Type>,
    pub yield_annotated: bool,
    pub is_lambda: bool,
    /// A lambda obtains void from its contextual signature, without an annotation.
    pub contextual_void: bool,
    /// compiler.md §286 rule 3: lambda position and diagnostic status.
    pub inferred_void: Option<(Pos, bool)>,
    /// A constructor or a setter: `return e` keeps its S100, and `e` is not
    /// a `void` operand of compiler.md §237 rule 2 (§237 rule 1).
    pub rejects_return_operand: bool,
    /// The position of a `return` whose conditional operand splits into
    /// one return per leaf, and whether its leaves gave the diagnostic of
    /// compiler.md §237 rule 5.
    pub void_split: Option<(Pos, bool)>,
    /// The body runs later than the code around it: a function, a method,
    /// a getter, a setter, a constructor, an instance field initializer, a
    /// parameter default, or a lambda that is not called at once
    /// (compiler.md §241 rule 2).
    pub deferred: bool,
    pub lambda_id: Option<hir::LambdaId>,
    /// The start offset of a lambda (compiler.md §376 rule 6).
    pub start: u32,
    pub captures: Shared<Vec<hir::Capture>>,
    pub this_ty: Option<Type>,
    pub missing_this_site: Option<RejectionSite>,
    pub static_this_class: Option<ClassId>,
    pub super_call_available: bool,
}

type NarrowingFacts = Shared<std::collections::BTreeSet<NarrowingFact>>;
type LoopBreakFacts = Vec<(usize, Vec<LoopEdge>, Vec<LoopEdge>)>;

#[derive(Clone, Debug)]
pub(crate) struct LoopEdge {
    facts: NarrowingFacts,
    notes: NarrowingFacts,
    finally_ended: FinallyEndedFacts,
}
type SwitchBreakFacts = Vec<(u32, Vec<LoopEdge>)>;
/// Path and lexical scope of a local fact ended on a finalizer jump edge.
type FinallyEndedFacts = Shared<std::collections::BTreeSet<(String, Option<usize>)>>;

/// Per-body checking state: scope stack, frames, and the narrowing set of
/// path keys known non-null or present (C7, §43).
#[derive(Debug, Clone)]
pub(crate) struct FnCtx<'p> {
    /// A whole local const initializer that can name its running lambda (§284).
    pub lambda_initializer: Option<(oxc_span::Span, String, bool)>,
    pub frames: Shared<Vec<Frame>>,
    pub lexical_class: Option<ClassId>,
    /// The generic class template whose body encloses a moved local
    /// function: its instances share that body (§207.1 rule 2a).
    pub lexical_template: Option<String>,
    parameter_decisions: Shared<HashSet<(usize, String)>>,
    /// Defaults execute in the caller, outside the receiver's method frame.
    parameter_default: bool,
    pub constructor_body: bool,
    field_initializer: Option<field_initializer::FieldInitializer>,
    descriptor_default: Option<Type>,
    descriptor_numeric_operand: bool,
    /// The assignment target in check is the target of a compound
    /// assignment, an increment, or a decrement (§209.1 rule 3).
    arithmetic_write: bool,
    pub scopes: Shared<Vec<Scope<'p>>>,
    pub narrowed: NarrowingFacts,
    /// Expression facts of compiler.md §402 rules 1 and 2.
    pub never_values: HashMap<Pos, narrowing_fact::NullSource>,
    /// Scope indices that contain hidden path facts.
    pub shadowed_narrowing_scopes: Shared<std::collections::BTreeSet<usize>>,
    pub ended_shared_narrowing: NarrowingFacts,
    pub finally_ended_narrowing: FinallyEndedFacts,
    failed_loop_finally_causes: Rc<RefCell<HashMap<oxc_span::Span, LoopEdge>>>,
    /// Entry narrowing facts ended at each active loop head (§308 rule 1).
    pub loop_ended_narrowing: Shared<Vec<loop_narrowing_note::EndedLoopFacts>>,
    pub loop_depth: u32,
    /// The handle locals of the adopted returns of this function, one for
    /// each handle type, and their completion state local (compiler.md
    /// §236 rule 2a).
    pub adoptions: Vec<async_return::Adoption>,
    pub switch_depth: u32,
    pub switch_break_facts: Shared<SwitchBreakFacts>,
    pub loop_break_facts: Shared<LoopBreakFacts>,
    /// A failed §315 assumption stays failed across enclosing-loop retries.
    /// Unlike flow snapshots, this memo belongs to the entire body check.
    failed_loop_assumptions: Rc<RefCell<HashSet<oxc_span::Span>>>,
    pub flow_reachable: bool,
    /// Each async handle creation or async-handle parameter in this body.
    pub async_origins: Shared<Vec<AsyncOrigin>>,
    pub group_origins: HashSet<u32>,
    /// Compiler temporaries preserve the origin kind of their source operand (§317).
    pub async_operand_origins: Shared<HashMap<String, AsyncOrigins>>,
    /// Owner-scoped local declarations required by rewritten expressions.
    synthetic_owners: Shared<Vec<SyntheticPrefix>>,
    synthetic_owner_kinds: Shared<Vec<SyntheticOwnerKind>>,
    diagnostics: DiagnosticSink,
}

/// Shared order-preserving diagnostic destination for the checker and its body contexts.
#[derive(Clone, Debug, Default)]
pub(crate) struct DiagnosticSink(Rc<RefCell<Vec<Diagnostic>>>);

impl DiagnosticSink {
    fn push(&self, diagnostic: Diagnostic) {
        self.0.borrow_mut().push(diagnostic);
    }

    fn extend(&self, diagnostics: impl IntoIterator<Item = Diagnostic>) {
        self.0.borrow_mut().extend(diagnostics);
    }

    fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    fn len(&self) -> usize {
        self.0.borrow().len()
    }

    /// A copy of each diagnostic after the first `start`.
    fn since(&self, start: usize) -> Vec<Diagnostic> {
        self.0.borrow().get(start..).unwrap_or_default().to_vec()
    }

    /// Drops each diagnostic after the first `start` that is equal to one
    /// in `earlier`.
    fn drop_repeats(&self, start: usize, earlier: &[Diagnostic]) {
        let mut diagnostics = self.0.borrow_mut();
        let mut index = 0;
        diagnostics.retain(|diagnostic| {
            let keep = index < start
                || !earlier.iter().any(|first| {
                    first.code == diagnostic.code
                        && first.message == diagnostic.message
                        && first.pos == diagnostic.pos
                });
            index += 1;
            keep
        });
    }

    fn take(&self) -> Vec<Diagnostic> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}

/// The source construct that owns a synthetic prefix and its diagnostic position.
#[derive(Debug, Clone)]
enum SyntheticOwnerKind {
    Statement(Pos),
    Declarator(Pos),
    ForInit(Pos),
    ForCond(Pos),
    ForUpdate(Pos),
    ArrowBody(Pos),
    Initializer(Pos),
    SwitchCase(Pos),
}

impl SyntheticOwnerKind {
    fn pos(&self) -> &Pos {
        match self {
            Self::Statement(pos)
            | Self::Declarator(pos)
            | Self::ForInit(pos)
            | Self::ForCond(pos)
            | Self::ForUpdate(pos)
            | Self::ArrowBody(pos)
            | Self::Initializer(pos)
            | Self::SwitchCase(pos) => pos,
        }
    }
}

/// Synthetic declarations awaiting placement in their owner's statement list.
#[derive(Debug, Clone, Default)]
#[must_use]
struct SyntheticPrefix(Shared<Vec<hir::Stmt>>, Option<SyntheticUse>);

/// The operand whose synthetic local an initializer cannot declare
/// (§82.1 rule 3, §201.1 rule 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SyntheticUse {
    /// A non-place receiver or index of the named operator.
    Operand(&'static str),
    /// The receiver of a `push` with two or more arguments.
    PushReceiver,
    /// An argument of a `push` with two or more arguments.
    PushArgument,
}

impl SyntheticUse {
    /// The rejection site and text in an initializer with no statement list.
    fn initializer_rejection(self) -> (RejectionSite, String) {
        match self {
            Self::Operand(operator) => (
                RejectionSite::InitializerNonPlaceOptionalReceiver,
                format!(
                    "a non-place receiver or index of `{operator}` cannot be used in an initializer"
                ),
            ),
            Self::PushReceiver => (
                RejectionSite::InitializerPushSyntheticLocal,
                "a non-place receiver or index of `push` cannot be used in an initializer"
                    .to_owned(),
            ),
            Self::PushArgument => (
                RejectionSite::InitializerPushSyntheticLocal,
                "an argument of a `push` with two or more arguments needs a synthetic local, \
                 which an initializer cannot declare"
                    .to_owned(),
            ),
        }
    }
}

impl SyntheticPrefix {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn push(&mut self, statement: hir::Stmt) {
        self.0.push(statement);
    }

    fn into_statements(self) -> Vec<hir::Stmt> {
        self.0.into_inner()
    }
}

impl IntoIterator for SyntheticPrefix {
    type Item = hir::Stmt;
    type IntoIter = std::vec::IntoIter<hir::Stmt>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// Explicit access to a body's expression for prefix rejection and its original diagnostic position.
trait SyntheticOwnerResult {
    fn expression_mut(&mut self) -> Option<&mut hir::Expr>;
}

impl SyntheticOwnerResult for hir::Expr {
    fn expression_mut(&mut self) -> Option<&mut hir::Expr> {
        Some(self)
    }
}

impl SyntheticOwnerResult for bool {
    fn expression_mut(&mut self) -> Option<&mut hir::Expr> {
        None
    }
}

impl SyntheticOwnerResult for Vec<hir::Stmt> {
    fn expression_mut(&mut self) -> Option<&mut hir::Expr> {
        None
    }
}

#[cfg(test)]
impl<T, E> SyntheticOwnerResult for Result<T, E> {
    fn expression_mut(&mut self) -> Option<&mut hir::Expr> {
        None
    }
}

impl<'p> FnCtx<'p> {
    pub(crate) fn new(
        ret: Type,
        is_generator: bool,
        this_ty: Option<Type>,
        evaluation: Evaluation,
        diagnostics: DiagnosticSink,
    ) -> Self {
        FnCtx {
            lambda_initializer: None,
            lexical_class: None,
            lexical_template: None,
            parameter_decisions: HashSet::new().into(),
            parameter_default: false,
            constructor_body: false,
            field_initializer: None,
            descriptor_default: None,
            descriptor_numeric_operand: false,
            arithmetic_write: false,
            frames: vec![Frame {
                null_exits: Default::default(),
                ret,
                result_kind: crate::check::expr::ContextKind::Contextual,
                is_generator,
                is_async: false,
                yield_ty: None,
                yield_annotated: false,
                is_lambda: false,
                contextual_void: false,
                inferred_void: None,
                rejects_return_operand: false,
                void_split: None,
                deferred: evaluation == Evaluation::Deferred,
                lambda_id: None,
                start: 0,
                captures: Vec::new().into(),
                this_ty: this_ty.clone(),
                missing_this_site: None,
                static_this_class: None,
                super_call_available: false,
            }]
            .into(),
            scopes: vec![{
                let mut scope = Scope::default();
                if let Some(ty) = this_ty {
                    scope.insert_local(
                        "this".to_string(),
                        Local {
                            annotated: false,
                            ty,
                            mutable: false,
                            async_origins: Default::default(),
                            caught: false,
                            function_value_required: None,
                            assignment: Default::default(),
                        },
                        false,
                    );
                }
                scope
            }]
            .into(),
            narrowed: Default::default(),
            never_values: Default::default(),
            shadowed_narrowing_scopes: Default::default(),
            ended_shared_narrowing: Default::default(),
            finally_ended_narrowing: Default::default(),
            failed_loop_finally_causes: Default::default(),
            loop_ended_narrowing: Default::default(),
            loop_depth: 0,
            adoptions: Vec::new(),
            switch_depth: 0,
            switch_break_facts: Vec::new().into(),
            loop_break_facts: Vec::new().into(),
            failed_loop_assumptions: Default::default(),
            flow_reachable: true,
            async_origins: Vec::new().into(),
            group_origins: HashSet::new(),
            async_operand_origins: Default::default(),
            synthetic_owners: Vec::new().into(),
            synthetic_owner_kinds: Vec::new().into(),
            diagnostics,
        }
    }

    /// Runs one owner and returns its body result and prefix, including after an early return.
    ///
    /// Place `Statement` before its statement and `Declarator` before its own `Let`.
    /// Place `ForInit` before the loop, `ForCond` at the loop-body head, and `ForUpdate` in the step.
    /// Place `ArrowBody` at the body head. `Initializer` and `SwitchCase` reject prefixes and return an empty prefix.
    #[must_use = "use the body result and place the returned prefix in its owner's statement list"]
    fn with_synthetic_owner<R: SyntheticOwnerResult>(
        &mut self,
        kind: SyntheticOwnerKind,
        body: impl FnOnce(&mut Self) -> R,
    ) -> (R, SyntheticPrefix) {
        self.synthetic_owners.push(SyntheticPrefix::default());
        self.synthetic_owner_kinds.push(kind.clone());
        let mut result = body(self);
        let pos = result
            .expression_mut()
            .map(|expression| expression.pos.clone())
            .unwrap_or_else(|| kind.pos().clone());
        let rejects_prefix = matches!(
            kind,
            SyntheticOwnerKind::Initializer(_) | SyntheticOwnerKind::SwitchCase(_)
        );
        let mut prefix = self.synthetic_owners.pop().unwrap_or_default();
        self.synthetic_owner_kinds.pop();
        if rejects_prefix && !prefix.is_empty() {
            let (site, message) = match prefix.1 {
                Some(operand) => operand.initializer_rejection(),
                None => (
                    RejectionSite::InitializerNonPlaceOptionalReceiver,
                    "a non-place receiver of `??` or `?.` cannot be used in an initializer"
                        .to_owned(),
                ),
            };
            let diagnostic = diagnostic(site, message, pos.clone());
            self.diagnostics.push(diagnostic);
            prefix = SyntheticPrefix::default();
            if let Some(expression) = result.expression_mut() {
                expression.kind = hir::ExprKind::Null;
                expression.ty = Type::Error;
            }
        }
        (result, prefix)
    }

    /// Pushes a prefix statement that the operand `operand` needs.
    fn push_logical_synthetic_prefix(&mut self, statement: hir::Stmt, operand: SyntheticUse) {
        let owner = self
            .synthetic_owners
            .last_mut()
            .expect("a synthetic prefix must have an owner");
        owner.1.get_or_insert(operand);
        owner.push(statement);
    }

    fn push_synthetic_prefix(&mut self, statement: hir::Stmt) {
        self.synthetic_owners
            .last_mut()
            .expect("a synthetic prefix must have an owner")
            .push(statement);
    }

    /// Returns true if a local scope owns the name.
    pub(crate) fn owns_local_name(&self, name: &str) -> bool {
        self.scopes.iter().rev().any(|scope| {
            scope.vars.contains_key(name)
                || scope.pending.contains(name)
                || scope.switch_declarations.contains_key(name)
        })
    }

    /// Declares a local. Returns false if the current scope already contains the name.
    pub(crate) fn declare(&mut self, name: &str, local: Local, rejected: bool) -> bool {
        if let Some(scope) = self.scopes.last_mut() {
            if scope.vars.contains_key(name) {
                return false;
            }
            scope.pending.remove(name);
            scope.insert_local(name.to_string(), local, rejected);
            let prefix = format!("{name}.");
            // compiler.md §378 rule 1: the null fact of a place belongs to
            // the binding at the root of the place.
            let hidden = |key: &NarrowingFact| {
                key.key == name
                    || key.starts_with(&prefix)
                    || key.null_place().is_some_and(|place| place.rooted_at(name))
            };
            scope
                .shadowed_narrowing
                .extend_facts(self.narrowed.iter().filter(|key| hidden(key)).cloned());
            self.narrowed.retain(|key| !hidden(key));
            scope.shadowed_ended_shared.extend_facts(
                self.ended_shared_narrowing
                    .iter()
                    .filter(|key| *key == name || key.starts_with(&prefix))
                    .cloned(),
            );
            self.ended_shared_narrowing
                .retain(|key| key != name && !key.starts_with(&prefix));
            if !scope.shadowed_narrowing.is_empty() || !scope.shadowed_ended_shared.is_empty() {
                self.shadowed_narrowing_scopes.insert(self.scopes.len() - 1);
            }
        }
        true
    }

    /// Exits a scope and restores the facts hidden by its declarations.
    pub(crate) fn pop_scope(&mut self) {
        if let Some(scope) = self.scopes.pop() {
            self.finally_ended_narrowing
                .retain(|(_, scope)| *scope != Some(self.scopes.len()));
            self.shadowed_narrowing_scopes.remove(&self.scopes.len());
            if !scope.vars.is_empty() {
                self.narrowed.retain(|key| {
                    !scope.vars.contains_key(stmt::root_of(key))
                        && !key.leaves_const_scope(&scope.const_keys)
                });
            }
            if !scope.shadowed_narrowing.is_empty() {
                self.narrowed.extend_facts(scope.shadowed_narrowing);
            }
            if !scope.shadowed_ended_shared.is_empty() {
                self.ended_shared_narrowing
                    .extend_facts(scope.shadowed_ended_shared);
            }
        }
    }

    /// Removes a declaration reservation after the declaration fails.
    pub(crate) fn discard_pending(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.pending.remove(name);
        }
    }
}

/// The checker.
pub(crate) struct Checker<'p> {
    pub enabled_modules: Vec<String>,
    task_group_type: bool,
    task_group_local: bool,
    task_group_parameters: bool,
    deciding_type: bool,
    /// Unannotated lambda results currently being inferred (§290).
    lambda_result_inference: Vec<initializer::LambdaResultInference>,
    result_dependencies: result_dependency::ResultDependencies,
    inferring_result_operand: bool,
    generic_callback_context: bool,
    optional_argument_read: Option<String>,
    /// The contextual result type of the next lambda with no result
    /// annotation; the body still decides the result (§186 rule 4).
    lambda_result_hint: Option<Type>,
    /// The next lambda with no result annotation takes `void` as the
    /// context of its result (compiler.md §238 rule 2).
    lambda_void_context: bool,
    /// The next lambda is the callee of a call, so its body runs at once
    /// (compiler.md §241 rule 2).
    lambda_called_at_once: bool,
    /// The lambdas that stay in their function (compiler.md §374 rule 1).
    staying: staying::StayingLambdas,
    called_write_names: HashMap<oxc_span::Span, std::collections::HashSet<String>>,
    /// The arrow that is the active worker entry (compiler.md §362 rule 5).
    worker_arrow: Option<expr::worker_arrow::WorkerArrow>,
    /// The lambda written at a Promise callback argument (§329 rule 2).
    reaction_lambda: Option<oxc_span::Span>,
    /// The parameters and the result of a built-in callback place with an
    /// optional trailing index, for the leaves of the next conditional
    /// (compiler.md §242 rule 1a).
    callback_leaf_place: Option<type_rules::CallbackLeaves>,
    /// The place of the leaves of the next conditional, `&&`, or `||`
    /// (compiler.md §300 rule 1, §258 rule 3).
    void_leaf_place: Option<expr::VoidLeafPlace>,
    /// The direct call operand of an `await` expression statement (§289 rule 1a).
    void_catch_statement: Option<oxc_span::Span>,
    /// The position of the name of each class, generic class, and enum
    /// declared in a program file, by file and name (compiler.md §241
    /// rule 1).
    declaration_starts: HashMap<(usize, String), Pos>,
    /// Access positions already diagnosed by §241 rule 1, including
    /// the member position of a static field read or write.
    diagnosed_class_accesses: Vec<Pos>,
    initializer_call: Option<oxc_span::Span>,
    active_call: Option<oxc_span::Span>,
    /// The contextual type of the active call (§212 rule 1).
    active_call_context: Option<Type>,
    /// The fallback call whose context only supplies missing candidates (§319).
    nullish_fallback_call: Option<(oxc_span::Span, Type)>,
    /// Each call that `mark_operand_calls` marks. Such a call has no
    /// contextual type (§212 rule 1a).
    operand_calls: transaction::Set<oxc_span::Span>,
    /// The context of the call that ends the optional chain being checked
    /// (§232 rule 1).
    optional_chain_context: Option<Type>,
    /// Each type argument entry of an active call that the checker did not
    /// read yet (§230 rule 3).
    type_argument_watch: transaction::Set<oxc_span::Span>,
    /// The count of type arguments that a built-in call reads, by call
    /// span (§230 rule 3).
    type_argument_takes: transaction::Map<oxc_span::Span, usize>,
    /// Each call with a type argument list that reaches a user method
    /// (`true`) or a user function or function value (§231 rule 1).
    type_argument_user_calls: transaction::Map<oxc_span::Span, bool>,
    function_value_decision: bool,
    initializer_root: Option<oxc_span::Span>,
    static_method_owners: transaction::Map<String, (ClassId, String)>,
    /// The file and the class name of the class body that encloses each
    /// moved local function, by function symbol (§207.1 rule 2a).
    local_function_classes: transaction::Map<String, (usize, String)>,
    next_deferred_id: usize,
    expression_work: Vec<Option<usize>>,
    array_literal_depth: usize,
    conditional_array_operands: Vec<oxc_span::Span>,
    deferred_expressions: transaction::Vector<DeferredExpression<'p>>,
    deferred_captures: transaction::Map<hir::LambdaId, Vec<hir::Capture>>,
    pending_function_bodies: transaction::Vector<deferred_body::PendingFunctionBody<'p>>,
    narrowing_analysis: Option<narrowing::Analysis>,
    narrowing_helper_symbols: HashSet<hir::Symbol>,
    pub prog: &'p ParsedProgram<'p>,
    pub diags: DiagnosticSink,
    /// Unchanged empty context for independent field initializer snapshots.
    initializer_context: Option<FnCtx<'p>>,
    pub classes: transaction::Vector<hir::ClassDef>,
    pub class_sigs: transaction::Vector<ClassSig<'p>>,
    pub class_ids: transaction::Map<String, ClassId>,
    pub enums: Vec<hir::EnumDef>,
    pub string_aliases: Vec<hir::StringAliasDef>,
    pub fn_sigs: transaction::Map<String, FnSig<'p>>,
    pub functions: Vec<hir::Function>,
    pub worker_entries: Vec<hir::WorkerEntry>,
    pub global_sigs: transaction::Map<String, GlobalSig<'p>>,
    pub globals: Vec<hir::Global>,
    pub generic_fns: HashMap<String, GenericFn<'p>>,
    pub generic_classes: HashMap<String, GenericClass<'p>>,
    /// Every module-level interface declaration, in source order (§208).
    pub(crate) interfaces: Vec<interface::InterfaceDef<'p>>,
    /// The interfaces that each implementing class declares (§208.1 rule 3).
    pub(crate) implements: interface::ImplementsClauses,
    pub instance_symbols: transaction::Map<String, String>,
    pub file_scopes: Vec<HashMap<String, ScopeBinding>>,
    pub exports: Vec<HashMap<String, ScopeItem>>,
    export_definitions: Vec<BTreeMap<String, exports::ExportBinding>>,
    pub top_level: Vec<hir::Stmt>,
    pub poison_missing_modules: HashSet<String>,
    pub poisoned_imports: Vec<hir::PoisonedImport>,
    /// Use sites that already report a value use of a type-only import.
    pub type_only_value_uses: transaction::Set<(usize, u32, u32)>,
    /// Rejected local names in the active statement scope.
    pub rejected_local_names: Vec<Shared<std::collections::BTreeSet<String>>>,
    /// Rejected mirror module exports, keyed by normalized module name.
    pub rejected_module_exports: HashMap<String, HashSet<String>>,
    pub cur_file: usize,
    pub subst: HashMap<String, Type>,
    /// Global ambient names contributed by ingested mirror (`.d.ts`)
    /// files (§12.2): handles, boundary structs, enums, foreign functions,
    /// ambient constants. Consulted after the per-file scope.
    pub ambient_scope: HashMap<String, ScopeBinding>,
    /// Resolved signatures of foreign functions, keyed by symbol name.
    pub foreign_sigs: HashMap<String, FnSig<'p>>,
    /// Foreign function definitions, in mirror declaration order.
    pub foreign_defs: Vec<hir::ForeignFn>,
    /// Mirrors that contribute foreign functions, in source order.
    pub foreign_mirrors: Vec<hir::ForeignMirror>,
    /// Mirror id assigned to each ambient file that contributes functions.
    pub foreign_mirror_ids: HashMap<usize, hir::ForeignMirrorId>,
    /// Class ids that are opaque handles (empty branded nominal types).
    pub handle_classes: HashSet<ClassId>,
    /// Class ids that an ambient `declare class` declares, in a mirror or
    /// in a program file. compiler.md §108.4 rule 5 rejects `new` on the
    /// program-file half; §108.1 rule 3 keeps every field outside rule 1.
    pub declared_classes: HashSet<ClassId>,
    /// Runtime handle classification for each entry in `classes`.
    pub type_handle_classes: Vec<crate::types::HandleClass>,
    /// Class ids that are boundary structs: value-layout structs whose
    /// fields may hold boundary types (`X | null`, `object | null`,
    /// function pointers) outside the ordinary C2 value-field whitelist.
    pub boundary_classes: HashSet<ClassId>,
    /// Mirror `type` aliases (function-pointer typedefs, flag-set integer
    /// aliases), resolved to language types.
    pub type_aliases: HashMap<String, Type>,
    /// Module-level transparent aliases (compiler.md §202), in
    /// declaration order.
    pub source_aliases: Vec<source_alias::SourceAlias>,
    /// True while the aliases resolve: an instance defers its members.
    pub defer_instance_shapes: bool,
    /// Instances whose members wait for every alias (§202.1 rule 3).
    pub pending_instance_shapes: transaction::Vector<generics::PendingInstanceShape>,
    /// True while resolving mirror declarations: the boundary null forms
    /// (`Struct | null`, `object`/`object | null`) are legal here and
    /// rejected elsewhere (C7).
    pub in_boundary: bool,
    /// True while the checker resolves the `get` or `set` method of a class
    /// with an index signature: `?` keeps its rejection (compiler.md §406 rule 8).
    pub index_accessor_method: bool,
    /// True while the next resolved annotation is the declared result of a
    /// module-level function declaration or a class method, the one
    /// position of `T | undefined` (compiler.md §195.1 rule 4). The type
    /// resolution reads and clears it, so a nested position never sees it.
    pub undefined_result: bool,
    /// True while resolving a boundary position that accepts a wire-mapped
    /// alias: a foreign-function signature, a boundary-struct member, or a
    /// mirror-class constructor parameter (§50.2, §52.2).
    pub allow_wire_alias_boundary: bool,
    /// True while resolving a `Map`/`Set` key argument. It lets the
    /// resolver preserve otherwise-banned key shapes (`object`,
    /// `T | null`) long enough to emit the Q24-specific S014 diagnostic
    /// instead of an unrelated general type diagnostic.
    pub in_assoc_key: bool,
    /// True while resolving the type arguments of a container
    /// construction whose contextual type is the error type. The
    /// declaration that gives the context reported the failure, so an
    /// affine argument at any depth reports nothing more (§132 rule 2).
    pub in_poisoned_context: bool,
    /// True only while checking the argument expression of
    /// `JSON.stringify`. Like `in_assoc_key`, it preserves a banned
    /// `object` assertion long enough for the Q28 call to issue its
    /// required S014 instead of an unrelated general-type diagnostic.
    pub in_json_argument: bool,
    /// True while the checker checks a `for…of` subject expression. It
    /// stays true for every expression in that subject, a closure body
    /// included. `compiler.md` §103.2 rule 4 owns this behaviour.
    pub in_for_of_subject: bool,
    /// The divergence for an aggregate type in the current declaration.
    pub aggregate_type_site: Option<RejectionSite>,
    /// Aggregate type annotations whose byte size depends on a class
    /// layout and must therefore be checked after signature resolution.
    pub pending_layouts: Vec<(Type, Pos, &'static str)>,
    /// Mirror constants (§364), keyed by symbol. Each reference
    /// folds to the value, so no tier reads a global for it.
    pub ambient_int_consts: HashMap<String, mirror_constant::MirrorConstant>,
    /// The value of each module `const` that the checker evaluated after
    /// signature resolution, keyed by symbol; `None` is "no value"
    /// (compiler.md §370 rules 1 and 6).
    literal_const_memo: RefCell<HashMap<String, Option<mirror_constant::LiteralConst>>>,
    /// Monotonic id for checker-generated storage that stabilizes a
    /// `for…of` subject across the fused loop.
    pub next_for_of_id: usize,
    /// Earlier const reads reconsidered after forward group links are known (§293).
    pub earlier_member_reads: transaction::Map<hir::LambdaId, Vec<lambda_group::EarlierRead<'p>>>,
    /// Monotonic lambda unit identity (compiler.md §137 rule 5b).
    pub next_lambda_id: usize,
    /// Check order keeps synthetic parameter names independent of forward identities (§293 rule 1).
    pub next_lambda_ordinal: usize,
    /// Checker-generated module globals for regex-literal source sites.
    ///
    /// Each initializer compiles and allocates one rooted handle; every
    /// evaluation of the literal reads that handle.
    pub regex_literals: transaction::Map<(String, u32, u32), String>,
    /// Monotonic suffix for collision-free regex-literal global names.
    pub next_regex_literal_id: usize,
    /// Monotonic suffix for switch-body disposal storage.
    pub next_using_switch_id: usize,
    /// The shared Error-family class, declared first (compiler.md §119.1 rule 6).
    pub error_class: ClassId,
    /// This suffix keeps compound-write operand locals unique.
    pub next_compound_local_id: usize,
    /// Monotonic suffix for the storage that holds a binding pattern's
    /// source, which every pattern evaluates one time (§107.2).
    pub next_pattern_id: usize,
    /// The opaque type parameter types of the running opaque check
    /// (compiler.md §135.1 rule 1). Empty outside that check.
    pub opaque_params: HashMap<ClassId, opaque::OpaqueType>,
    /// The members of value classes that store through `this`, for the
    /// current class vector (compiler.md §375 rule 4).
    storing_members: RefCell<path_store::StoringMembers>,
    /// The generic class instances that the running opaque check made at
    /// an opaque type argument (§143 rule 2a).
    pub opaque_instances: HashSet<ClassId>,
    /// True while the opaque check starts its root instance, whose body
    /// is checked (compiler.md §135.1 rule 1).
    pub opaque_root: bool,
    /// The diagnostic range of each per-instance check of a generic body,
    /// read by the merge of §135.1 rule 3.
    pub instance_diagnostic_ranges: Vec<std::ops::Range<usize>>,
    /// The template key and the type arguments of each generic class
    /// instance, read by the constraint relation of compiler.md §135.1
    /// rule 2b.
    pub instance_arguments: transaction::Map<ClassId, (String, Vec<Type>)>,
    /// Instance bodies wait until every module signature resolves (§138 rule 1).
    pub signatures_resolved: bool,
    /// Instances with bodies that wait for the signature pass (§138 rule 1).
    pub pending_instance_bodies:
        transaction::Vector<(ClassId, Vec<instance_chain::InstanceRequest>)>,
    /// The active requests for generic instances (compiler.md §140 rule 1).
    pub instance_chain: Vec<instance_chain::InstanceRequest>,
    /// Symbolic edges from the opaque check, retained for inferred instance requests (§149).
    pub inferred_edges:
        transaction::Map<(String, u32, u32), Vec<Vec<instance_chain::ParameterEdge>>>,
    /// One request site per cycle, including rotations of its templates (§140 acceptance 2).
    pub growing_cycles: transaction::Vector<(Vec<Pos>, Pos)>,
    /// Diagnostic indices and argument ranges for S011 priority (§140 acceptance 2).
    pub growth_reports: Vec<(usize, Pos, Pos)>,
    /// The loop narrowing effects of the opaque check's bodies, collected
    /// by the provisional run (compiler.md §135.1 rule 1).
    opaque_loop_effects: narrowing::Analysis,
}

#[cfg(test)]
mod tests {
    use crate::{check_program, RuleCode, SourceFile};

    #[test]
    fn synthetic_owner_returns_its_prefix_after_question_mark() {
        use super::{DiagnosticSink, FnCtx, SyntheticOwnerKind};
        use crate::{hir, types::Type, Pos};

        let diagnostics = DiagnosticSink::default();
        let mut fx = FnCtx::new(
            Type::Void,
            false,
            None,
            super::Evaluation::AtOnce,
            diagnostics.clone(),
        );
        let pos = Pos::new("test.ts", 1, 1);
        let statement = hir::Stmt::Let {
            name: "[[early]]".into(),
            ty: Type::Bool,
            mutable: false,
            dispose: false,
            init: hir::Expr {
                pending_work: None,
                kind: hir::ExprKind::Bool(true),
                ty: Type::Bool,
                pos: pos.clone(),
            },
            pos: pos.clone(),
        };
        let entry_depth = fx.synthetic_owners.len();
        let (outer_result, outer_prefix) = fx.with_synthetic_owner(
            SyntheticOwnerKind::Statement(pos.clone()),
            |fx| -> Result<(), ()> {
                fx.push_synthetic_prefix(statement.clone());
                let inner_depth = fx.synthetic_owners.len();
                let (result, prefix) = fx.with_synthetic_owner(
                    SyntheticOwnerKind::Statement(pos.clone()),
                    |fx| -> Result<(), ()> {
                        fx.push_synthetic_prefix(statement.clone());
                        Err(())?;
                        Ok(())
                    },
                );
                assert_eq!(result, Err(()));
                assert_eq!(*prefix.0, vec![statement.clone()]);
                assert_eq!(fx.synthetic_owners.len(), inner_depth);
                result?;
                Ok(())
            },
        );
        assert_eq!(outer_result, Err(()));
        assert_eq!(*outer_prefix.0, vec![statement]);
        assert_eq!(fx.synthetic_owners.len(), entry_depth);
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn reachable_import_of_an_absent_export_uses_s016() {
        let diagnostics = check_program(&[
            SourceFile::new("m.ts", "export const present: i32 = 1;\n"),
            SourceFile::entry(
                "main.ts",
                "import { missing } from \"./m\";\n\
                 export function main(): void { missing; }\n",
            ),
        ])
        .expect_err("the absent export must fail");

        assert_eq!(diagnostics.len(), 1, "diagnostics: {diagnostics:?}");
        assert_eq!(diagnostics[0].code, RuleCode::S016);
        assert_eq!(diagnostics[0].message, "`missing` is not exported by `./m`");
        assert_eq!(diagnostics[0].pos.file, "main.ts");
        assert_eq!(diagnostics[0].pos.line, 1);
    }

    /// compiler.md §103.1: `new Set<K>(source)` takes each accepted
    /// source kind, and one HIR call carries the source operand.
    #[test]
    fn set_source_construction_accepts_each_source_kind() {
        use crate::hir::{Callee, ExprKind, SetFn};
        use crate::types::Type;

        let module = check_program(&[SourceFile::entry(
            "main.ts",
            "export function main(): void {\n\
               const values: i32[] = [1, 2];\n\
               const fixed: FixedArray<i32, 2> = [1, 2];\n\
               const text: string = \"ab\";\n\
               const a: Set<i32> = new Set<i32>(values);\n\
               const b: Set<i32> = new Set<i32>(fixed);\n\
               const c: Set<i32> = new Set<i32>(a);\n\
               const d: Set<string> = new Set<string>(text);\n\
               print(`${a.size}${b.size}${c.size}${d.size}`);\n\
             }\n",
        )])
        .expect("every accepted source kind checks clean");

        let body = &module
            .functions
            .iter()
            .find(|function| function.name == "main")
            .expect("main")
            .body;
        let mut sources = Vec::new();
        for statement in body {
            let crate::hir::Stmt::Let { init, .. } = statement else {
                continue;
            };
            let ExprKind::Call {
                callee: Callee::Set(SetFn::New),
                args,
                ..
            } = &init.kind
            else {
                continue;
            };
            sources.push(args.first().map(|argument| argument.ty.clone()));
        }
        assert_eq!(
            sources,
            vec![
                Some(Type::Array(Box::new(Type::I32))),
                Some(Type::FixedArray(Box::new(Type::I32), 2)),
                Some(Type::Set(Box::new(Type::I32))),
                Some(Type::Str),
            ]
        );
    }

    /// compiler.md §103.1 rules 1, 5, and 6: each rejected source
    /// names its own reason.
    #[test]
    fn set_source_construction_rejects_a_map_and_a_generator() {
        for (source, needle) in [
            (
                "const m: Map<i32, string> = new Map<i32, string>();\n\
                 export function main(): void { const s: Set<i32> = new Set<i32>(m); }\n",
                "no tuple type",
            ),
            (
                "function* one(): Generator<i32> { yield 1; }\n\
                 export function main(): void { const s: Set<i32> = new Set<i32>(one()); }\n",
                "single-use",
            ),
            (
                "export function main(): void { const s: Set<i32> = new Set<i32>(1); }\n",
                "accepts T[], FixedArray<T, N>, Set<T>, or string",
            ),
        ] {
            let diagnostics = check_program(&[SourceFile::entry("main.ts", source)])
                .expect_err("the rejected source must fail");
            assert_eq!(diagnostics[0].code, RuleCode::S014);
            assert!(
                diagnostics[0].message.contains(needle),
                "diagnostic does not name `{needle}`: {}",
                diagnostics[0].message
            );
        }
    }

    /// compiler.md §103.2: the view rules read the receiver type, so a
    /// user class keeps `keys`, `values`, and `entries` as members.
    #[test]
    fn a_user_receiver_keeps_the_three_view_names_as_members() {
        check_program(&[SourceFile::entry(
            "main.ts",
            "function* one(): Generator<i32> { yield 1; }\n\
             class Bag {\n\
               keys(): Generator<i32> { return one(); }\n\
               values(): Generator<i32> { return one(); }\n\
               entries(): Generator<i32> { return one(); }\n\
             }\n\
             export function main(): void {\n\
               const bag: Bag = new Bag();\n\
               for (const key of bag.keys()) { print(`${key}`); }\n\
               for (const value of bag.values()) { print(`${value}`); }\n\
               for (const entry of bag.entries()) { print(`${entry}`); }\n\
             }\n",
        )])
        .expect("a user receiver keeps the three names");

        // The control: the same three names on a §14.1 container stay
        // subject-only, and `entries()` stays rejected.
        for (source, needle) in [
            (
                "export function main(): void {\n\
                   const values: i32[] = [1];\n\
                   const view = values.keys();\n\
                   print(`${view}`);\n\
                 }\n",
                "direct subject",
            ),
            (
                "export function main(): void {\n\
                   const values: Map<i32, i32> = new Map<i32, i32>();\n\
                   for (const entry of values.entries()) { print(`${entry}`); }\n\
                 }\n",
                "no tuple type",
            ),
            (
                "export function main(): void {\n\
                   const values: FixedArray<i32, 1> = [1];\n\
                   for (const value of values.values()) { print(`${value}`); }\n\
                 }\n",
                "subject-only fused view",
            ),
        ] {
            let diagnostics = check_program(&[SourceFile::entry("main.ts", source)])
                .expect_err("a container receiver keeps the view rules");
            assert!(
                diagnostics[0].message.contains(needle),
                "diagnostic does not name `{needle}`: {}",
                diagnostics[0].message
            );
        }
    }

    /// compiler.md §103.2 rule 4: the `for…of` subject environment does
    /// not depend on the member name. One program under two spellings
    /// gives one outcome.
    #[test]
    fn the_for_of_subject_environment_does_not_depend_on_the_member_name() {
        const PROGRAM: &str = "function* one(): Generator<i32> { yield 1; }\n\
             class Bag {\n\
               MEMBER<T>(): Generator<i32> { return one(); }\n\
             }\n\
             export function main(): void {\n\
               const bag: Bag = new Bag();\n\
               for (const value of bag.MEMBER<object>()) { print(`${value}`); }\n\
             }\n";
        let outcome = |member: &str| -> Vec<String> {
            let source = PROGRAM.replace("MEMBER", member);
            match check_program(&[SourceFile::entry("main.ts", &source)]) {
                Ok(_) => Vec::new(),
                Err(diagnostics) => diagnostics
                    .iter()
                    .map(|diagnostic| format!("{:?} {}", diagnostic.code, diagnostic.message))
                    .collect(),
            }
        };
        let ordinary = outcome("each");
        assert!(
            ordinary.is_empty(),
            "an ordinary member name must check clean: {ordinary:?}"
        );
        assert_eq!(
            outcome("values"),
            ordinary,
            "the subject environment reads the member name"
        );
    }
}

mod text;
mod text_module;

#[cfg(test)]
mod diagnostic_text_tests;

#[cfg(test)]
mod approximation_note_tests;

#[cfg(test)]
mod rejection_alternative_tests;
