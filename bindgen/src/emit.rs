//! Q13 boundary mapping and `.d.ts` emission
//! (`specs/blocks/collisions.md` §2, `specs/blocks/compiler.md` §12.2,
//! §13.2, §51).

use std::collections::{HashMap, HashSet};

use crate::clangfe::{Alias, Parsed};
use crate::cparse::{CField, Decl, ParseError};

/// The boundary role of a named C type, used to map its use sites.
#[derive(Debug, Clone)]
pub(super) enum Kind {
    Enum,
    /// `(pointer, count)` descriptor → `elem[]` at use sites.
    ArrayPair(String),
    /// A descriptor with a struct mirror for pointer uses; value uses keep `T[]`.
    ArrayPairStruct(String),
    /// `{ const char*; size_t; }` → `string` at use sites.
    StringView,
    Handle,
    FnPtr,
    Boundary,
    /// A scalar `typedef` alias (flag typedef, §13.2): use sites spell the
    /// alias name; the alias itself is emitted as a `type X = <scalar>`.
    Alias,
    /// A type supplied by another ambient mirror (§48). Use sites retain
    /// the C spelling and this mirror emits no declaration for it.
    External,
    /// A C typedef mapped to an ambient wire-mapped alias (§51). Direct
    /// function uses emit the alias spelling; neither side is declared here.
    CEnum(String),
}

fn header(include_spelling: &str) -> String {
    format!(
        "\
// GENERATED FILE — DO NOT EDIT.
//
// Ambient boundary mirror produced by this project's `bindgen` from
// `{include_spelling}`. Hand edits are overwritten; the byte-identical
// regeneration test (specs/blocks/compiler.md §12.2) fails on drift. Fix
// the generator, never this file (CLAUDE.md core principle 6).
//
// Boundary typing follows the Q13 rules (specs/blocks/collisions.md §2):
// opaque handles are branded interfaces; struct pointers and
// value-class-with-null are `X | null`; (pointer,count) descriptors are
// `T[]`; length-carrying string views are `string`; callback userdata
// slots are `object | null`. These declarations are global ambient (no
// import/export), like the language prelude.
"
    )
}

/// Emits the mirror text for the parsed header.
///
/// # Errors
///
/// Returns [`ParseError`] when a boundary use site names a C type that is
/// neither a mapped scalar/builtin nor a registered named type
/// (struct/enum/handle/alias/array-pair/string-view): the emitter fails
/// loud rather than write an invalid mirror (`specs/blocks/compiler.md`
/// §13.2).
#[cfg(test)]
fn emit(parsed: &Parsed) -> Result<String, ParseError> {
    emit_for_header(parsed, "header.h", &[], &[])
}

/// Emits a mirror with provenance naming `include_spelling`.
///
/// `explicit_callback_lifetimes` names the aggregates that take the
/// explicit callback lifetime (`specs/blocks/compiler.md` §111 rule 1).
///
/// # Errors
///
/// Returns [`ParseError`] under the same conditions as [`emit`], or when
/// one selected aggregate fails the §111 rule 1 checks, or a completion
/// declaration or selection violates §178 rules 4–6.
pub fn emit_for_header(
    parsed: &Parsed,
    include_spelling: &str,
    explicit_callback_lifetimes: &[String],
    completions: &[(String, String)],
) -> Result<String, ParseError> {
    validate_pointer_arrays(parsed)?;
    let mut registry = classify(parsed);
    registry.remove(crate::completion::ENDPOINT);
    let completions = crate::completion::select(parsed, &registry, completions)?;
    validate_nullable_positions(parsed, &registry)?;
    validate_boundary_positions(parsed, &registry)?;
    let reachable_callbacks = reachable_callbacks(parsed, &registry);
    validate_callback_shapes(parsed, &registry, &reachable_callbacks)?;
    crate::read_lowering::validate(parsed, &reachable_callbacks)?;
    let absorbed: HashSet<String> = registry
        .iter()
        .filter(|(_, kind)| matches!(kind, Kind::ArrayPair(_) | Kind::StringView))
        .map(|(name, _)| name.clone())
        .collect();
    let explicit_lifetimes = crate::callback_lifetime::select(
        parsed,
        &reachable_callbacks,
        &absorbed,
        explicit_callback_lifetimes,
    )?;
    let mut blocks: Vec<String> = Vec::new();
    let mut pending_fns: Vec<String> = Vec::new();
    // compiler.md §365 rule 5: each name that the mirror declares.
    let mut declared: HashSet<&str> = HashSet::new();

    let flush = |pending: &mut Vec<String>, blocks: &mut Vec<String>| {
        if !pending.is_empty() {
            blocks.push(pending.join("\n"));
            pending.clear();
        }
    };

    for decl in &parsed.decls {
        match decl {
            Decl::Enum { name, members } => {
                if parsed
                    .cenums
                    .iter()
                    .any(|mapping| mapping.typedef_name == *name)
                {
                    continue;
                }
                flush(&mut pending_fns, &mut blocks);
                declared.insert(name);
                blocks.push(emit_enum(name, members));
            }
            Decl::FnPtr { name, ret, params } => {
                if !reachable_callbacks.contains(name) {
                    continue;
                }
                flush(&mut pending_fns, &mut blocks);
                declared.insert(name);
                blocks.push(emit_fn_ptr(name, ret, params, &registry)?);
            }
            Decl::Handle { name } => {
                flush(&mut pending_fns, &mut blocks);
                declared.insert(name);
                blocks.push(emit_handle(name));
            }
            Decl::Struct { name, .. } if name == crate::completion::ENDPOINT => {}
            Decl::Struct { name, fields } => match registry.get(name) {
                // Array-pair descriptors and string views are absorbed
                // into `T[]` / `string` at use sites; no type is emitted.
                Some(Kind::ArrayPair(_)) | Some(Kind::StringView) => {}
                _ => {
                    flush(&mut pending_fns, &mut blocks);
                    declared.insert(name);
                    blocks.push(emit_struct(name, fields, &registry)?);
                }
            },
            Decl::Func { name, ret, params } => {
                declared.insert(name);
                if let Some(result) = completions.get(name) {
                    let visible = &params[..params.len() - 1];
                    pending_fns.push(format!(
                        "declare function {name}({}): Promise<{}>;",
                        param_sig("foreign function", name, visible, &registry)?,
                        result.mirror
                    ));
                } else {
                    pending_fns.push(emit_func(name, ret, params, &registry)?);
                }
            }
        }
    }
    flush(&mut pending_fns, &mut blocks);

    // Scalar aliases (§13.2, compiler.md §364 rule 9): a scalar `typedef` is
    // `type X = <scalar>`, and each constant of the alias type follows it as
    // `declare const NAME: X & V;`. Emitted after the declarations; TS hoists
    // type aliases, so a foreign signature that uses the alias can precede
    // it here.
    let mut alias_names: HashSet<&str> = HashSet::new();
    for alias in &parsed.aliases {
        if parsed
            .cenums
            .iter()
            .any(|mapping| mapping.typedef_name == alias.name)
        {
            continue;
        }
        let Some(scalar) = flag_alias_scalar(alias) else {
            continue;
        };
        alias_names.insert(alias.name.as_str());
        let mut block = format!("type {} = {scalar};", alias.name);
        for c in parsed
            .constants
            .iter()
            .filter(|c| c.type_base == alias.name)
        {
            // §364 rule 11 and §368 rule 7: an alias of a type that is not a
            // sized integer type, `f32`, or `f64` has no constant in the
            // mirror. §365 rule 5a: a reserved name is not a constant of
            // the mirror.
            if !constant::is_declaration_name(&c.name) {
                continue;
            }
            if let Some(value) = c.mirror_value(scalar) {
                declared.insert(&c.name);
                block.push_str(&format!(
                    "\ndeclare const {}: {} & {value};",
                    c.name, alias.name
                ));
            }
        }
        blocks.push(block);
    }
    // §364 rules 10 and 11, §368 rule 7: each file-scope constant of a
    // plain sized integer type, of `float`, or of `double`, in source order,
    // as one block after the aliases. `T` is the type of §364 rule 10 and
    // §365 rule 3a. §365 rule 5a: a reserved name is not a constant of the
    // mirror.
    let plain: Vec<String> = parsed
        .constants
        .iter()
        .filter(|c| !alias_names.contains(c.type_base.as_str()))
        .filter(|c| constant::is_declaration_name(&c.name))
        .filter_map(|c| {
            let scalar = constant::constant_scalar(c)?;
            let value = c.mirror_value(scalar)?;
            declared.insert(&c.name);
            Some(format!("declare const {}: {scalar} & {value};", c.name))
        })
        .collect();
    if !plain.is_empty() {
        blocks.push(plain.join("\n"));
    }
    // compiler.md §365 rules 3, 5, 5a, and 6, §368 rule 8: the integer and
    // the floating macros, as one block after the plain constants.
    declared.extend(alias_names.iter().copied());
    if let Some(block) = constant::macro_block(parsed, &alias_names, &declared) {
        blocks.push(block);
    }

    let mut out = header(include_spelling);
    if let Some(provenance) = emit_provenance(
        parsed,
        &registry,
        &reachable_callbacks,
        &explicit_lifetimes,
        &completions,
        include_spelling,
    )? {
        out.push('\n');
        out.push_str(&provenance);
        out.push('\n');
    }
    for block in &blocks {
        out.push('\n');
        out.push_str(block);
        out.push('\n');
    }
    Ok(out)
}

const NULLABLE_POSITION_HELP: &str = "only direct registered opaque-handle fields, \
boundary-struct pointer fields, and direct registered opaque-handle foreign-function \
parameters support `_Nullable`";

/// Rejects every visible `_Nullable` position except a direct registered
/// opaque-handle field (§31.2), a boundary-struct pointer field (§33), or a
/// direct registered opaque-handle foreign-function parameter (§35). The
/// frontend records qualifiers at every nested type layer, so a pair element
/// or an outer pointer qualifier reaches this check too instead of being
/// erased.
fn validate_nullable_positions(
    parsed: &Parsed,
    registry: &HashMap<String, Kind>,
) -> Result<(), ParseError> {
    for decl in &parsed.decls {
        match decl {
            Decl::Struct { name, fields } => {
                for field in fields.iter().filter(|field| field.nullable) {
                    let nullable_handle = is_direct_registered_handle(field, registry);
                    let nullable_struct_pointer = field.pointer
                        && field.array_len.is_none()
                        && matches!(
                            registry.get(&field.base),
                            Some(Kind::Boundary | Kind::ArrayPairStruct(_))
                        );
                    let lowered = nullable_handle || nullable_struct_pointer;
                    if !lowered {
                        return Err(ParseError(format!(
                            "`_Nullable` on struct `{name}` field `{}` of type `{}` has no \
                             boundary lowering; {NULLABLE_POSITION_HELP}",
                            field.name, field.base,
                        )));
                    }
                }
            }
            Decl::Func { name, ret, params } => {
                if ret.nullable {
                    return Err(ParseError(format!(
                        "`_Nullable` on foreign function `{name}` return type `{}` has no \
                         boundary lowering; {NULLABLE_POSITION_HELP}",
                        ret.base,
                    )));
                }
                for param in params.iter().filter(|param| param.nullable) {
                    if !is_direct_registered_handle(param, registry) {
                        return Err(ParseError(format!(
                            "`_Nullable` on foreign function `{name}` parameter `{}` of type \
                             `{}` has no boundary lowering; {NULLABLE_POSITION_HELP}",
                            param.name, param.base,
                        )));
                    }
                }
            }
            Decl::FnPtr { name, ret, params } => {
                if ret.nullable {
                    return Err(ParseError(format!(
                        "`_Nullable` on callback typedef `{name}` return type `{}` has no \
                         boundary lowering; {NULLABLE_POSITION_HELP}",
                        ret.base,
                    )));
                }
                if let Some(param) = params.iter().find(|param| param.nullable) {
                    return Err(ParseError(format!(
                        "`_Nullable` on callback typedef `{name}` parameter `{}` of type `{}` \
                         has no boundary lowering; {NULLABLE_POSITION_HELP}",
                        param.name, param.base,
                    )));
                }
            }
            Decl::Enum { .. } | Decl::Handle { .. } => {}
        }
    }
    Ok(())
}

// compiler.md §324 rule 1: FixedArray elements represent T, not T*.
fn validate_pointer_arrays(parsed: &Parsed) -> Result<(), ParseError> {
    for decl in &parsed.decls {
        let (owner, member, fields) = match decl {
            Decl::Func { name, params, .. } => {
                (format!("foreign function `{name}`"), "parameter", params)
            }
            Decl::Struct { name, fields } => (format!("struct `{name}`"), "field", fields),
            Decl::FnPtr { .. } | Decl::Enum { .. } | Decl::Handle { .. } => continue,
        };
        if let Some(field) = fields
            .iter()
            .find(|field| field.pointer && field.array_len.is_some())
        {
            return Err(ParseError(format!(
                "{owner} {member} `{}`: an array of pointers has no mirror type",
                field.name,
            )));
        }
    }
    Ok(())
}

fn is_direct_registered_handle(field: &CField, registry: &HashMap<String, Kind>) -> bool {
    !field.pointer
        && field.array_len.is_none()
        && matches!(
            registry.get(&field.base),
            Some(Kind::Handle | Kind::External)
        )
}

/// Types that a foreign parameter or result reaches (compiler.md §326 rule 4).
fn boundary_reachable_types(parsed: &Parsed) -> HashSet<&str> {
    let mut types = HashMap::new();
    let mut pending = Vec::new();
    for decl in &parsed.decls {
        match decl {
            Decl::Struct { name, .. } | Decl::FnPtr { name, .. } => {
                types.insert(name.as_str(), decl);
            }
            Decl::Func { ret, params, .. } => {
                pending.push(ret.base.as_str());
                pending.extend(params.iter().map(|param| param.base.as_str()));
            }
            Decl::Enum { .. } | Decl::Handle { .. } => {}
        }
    }
    let mut reached = HashSet::new();
    while let Some(name) = pending.pop() {
        if !reached.insert(name) {
            continue;
        }
        match types.get(name) {
            Some(Decl::Struct { fields, .. }) => {
                pending.extend(fields.iter().map(|field| field.base.as_str()));
            }
            Some(Decl::FnPtr { ret, params, .. }) => {
                pending.push(ret.base.as_str());
                pending.extend(params.iter().map(|param| param.base.as_str()));
            }
            _ => {}
        }
    }
    reached
}

/// Rejects C positions that the mirror vocabulary or either lowering
/// cannot represent without losing ABI information.
fn validate_boundary_positions(
    parsed: &Parsed,
    registry: &HashMap<String, Kind>,
) -> Result<(), ParseError> {
    let callback_names: HashSet<&str> = parsed
        .decls
        .iter()
        .filter_map(|decl| match decl {
            Decl::FnPtr { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    let has_foreign_function = parsed
        .decls
        .iter()
        .any(|decl| matches!(decl, Decl::Func { .. }));

    // A direct string-view field is lowered only when its owning boundary
    // struct crosses through a pointer parameter (§28). Keep this owner set
    // explicit so every other appearance can fail at bind time rather than
    // reaching two lowerings that store the one-word language string handle
    // where C expects the two-word view.
    let string_field_structs: HashSet<String> = parsed
        .decls
        .iter()
        .filter_map(|decl| match decl {
            Decl::Struct { name, fields }
                if matches!(
                    registry.get(name),
                    Some(Kind::Boundary | Kind::ArrayPairStruct(_))
                ) && fields
                    .iter()
                    .any(|field| matches!(registry.get(&field.base), Some(Kind::StringView))) =>
            {
                Some(name.clone())
            }
            _ => None,
        })
        .collect();
    let mut pointer_lowered = HashSet::new();
    let boundary_reached = boundary_reachable_types(parsed);

    for decl in &parsed.decls {
        let Decl::Struct { name, fields } = decl else {
            continue;
        };
        for field in fields {
            // compiler.md §326 rule 4: reject an element with no fixed-field pass.
            if boundary_reached.contains(name.as_str())
                && field.array_len.is_some()
                && matches!(
                    registry.get(&field.base),
                    Some(Kind::FnPtr | Kind::ArrayPair(_) | Kind::ArrayPairStruct(_))
                )
            {
                return Err(ParseError(format!(
                    "struct `{name}` field `{}`: fixed array element `{}` has no write-direction pass",
                    field.name, field.base
                )));
            }
        }
        if !string_field_structs.contains(name) {
            continue;
        }
        for field in fields {
            if matches!(registry.get(&field.base), Some(Kind::StringView)) {
                if field.pointer || field.array_len.is_some() {
                    return Err(ParseError(format!(
                        "string-field boundary struct `{name}` field `{}` uses string-view \
                         aggregate `{}` outside the supported direct by-value field position",
                        field.name, field.base
                    )));
                }
                continue;
            }
            // compiler.md §326 rule 4: fixed struct arrays use the element pass.
            if field.array_len.is_some() {
                if matches!(registry.get(&field.base), Some(Kind::Boundary)) {
                    validate_lowerable_boundary_aggregate(
                        parsed,
                        registry,
                        name,
                        &field.base,
                        &mut HashSet::new(),
                    )?;
                }
                continue;
            }
            match registry.get(&field.base) {
                Some(Kind::ArrayPair(_) | Kind::ArrayPairStruct(_)) => {
                    return Err(ParseError(format!(
                        "string-field boundary struct `{name}` field `{}` uses descriptor \
                         aggregate `{}`; combined absorbed aggregate fields are not lowered",
                        field.name, field.base
                    )));
                }
                // §187 rules 8 and 15: the scratch build lowers a callback
                // field, and the copy-back skips it.
                Some(Kind::FnPtr) => {}
                Some(Kind::Boundary) => {
                    validate_lowerable_boundary_aggregate(
                        parsed,
                        registry,
                        name,
                        &field.base,
                        &mut HashSet::new(),
                    )?;
                }
                Some(
                    Kind::Enum
                    | Kind::Handle
                    | Kind::Alias
                    | Kind::External
                    | Kind::CEnum(_)
                    | Kind::StringView,
                )
                | None => {}
            }
        }
    }

    for decl in &parsed.decls {
        match decl {
            Decl::Struct { name, fields } => {
                if let Some(Kind::ArrayPair(element) | Kind::ArrayPairStruct(element)) =
                    registry.get(name)
                {
                    if callback_names.contains(element.as_str()) {
                        return Err(ParseError(format!(
                            "descriptor struct `{name}` has callback-typedef element \
                             `{element}`; callback typedefs cannot be descriptor elements"
                        )));
                    }
                }
                if !matches!(
                    registry.get(name),
                    Some(Kind::ArrayPair(_) | Kind::StringView)
                ) {
                    // A descriptor aggregate used as one emitted struct
                    // field would also spell `T[]` in the mirror, but the
                    // struct lowering reconstructs an adjacent count-first
                    // pair, not a nested pointer-first descriptor. Reserve
                    // every emitted array field for a proven adjacency.
                    if let Some(field) = fields.iter().find(|field| {
                        !field.pointer
                            && matches!(
                                registry.get(&field.base),
                                Some(Kind::ArrayPair(_) | Kind::ArrayPairStruct(_))
                            )
                    }) {
                        return Err(ParseError(format!(
                            "struct `{name}` field `{}` embeds descriptor aggregate `{}`; \
                             emitted array fields are reserved for collapsed adjacent \
                             count/pointer pairs, and this aggregate position has no \
                             struct-field lowering",
                            field.name, field.base
                        )));
                    }
                }
                if !has_foreign_function
                    && !matches!(
                        registry.get(name),
                        Some(Kind::ArrayPair(_) | Kind::StringView)
                    )
                {
                    if let Some(field) = fields
                        .iter()
                        .find(|field| callback_names.contains(field.base.as_str()))
                    {
                        return Err(ParseError(format!(
                            "struct `{name}` field `{}` uses callback typedef `{}`, but \
                             the header declares no foreign function from which callback \
                             provenance can be emitted",
                            field.name, field.base
                        )));
                    }
                }
            }
            Decl::Func { name, ret, params } => {
                if string_field_structs.contains(&ret.base) {
                    let position = if ret.pointer {
                        "through a returned pointer"
                    } else {
                        "by value"
                    };
                    return Err(ParseError(format!(
                        "foreign function `{name}` returns string-field boundary struct \
                         `{}` {position}; only pointer parameters have a string-field lowering",
                        ret.base
                    )));
                }
                if !ret.pointer && ret.array_len.is_none() {
                    match registry.get(&ret.base) {
                        Some(Kind::StringView) => {
                            return Err(ParseError(format!(
                                "foreign function `{name}` returns string-view aggregate \
                                 `{}` by value; the boundary provenance vocabulary cannot \
                                 express string-view returns",
                                ret.base
                            )));
                        }
                        Some(Kind::ArrayPair(_) | Kind::ArrayPairStruct(_)) => {
                            return Err(ParseError(format!(
                                "foreign function `{name}` returns descriptor aggregate \
                                 `{}` by value; the boundary provenance vocabulary cannot \
                                 express descriptor returns",
                                ret.base
                            )));
                        }
                        Some(Kind::FnPtr) => {
                            return Err(ParseError(format!(
                                "foreign function `{name}` returns callback typedef `{}` \
                                 directly; callbacks are bindable only as mirrored struct \
                                 fields",
                                ret.base
                            )));
                        }
                        Some(
                            Kind::Enum
                            | Kind::Handle
                            | Kind::Boundary
                            | Kind::Alias
                            | Kind::External
                            | Kind::CEnum(_),
                        )
                        | None => {}
                    }
                }
                for (param_index, param) in params.iter().enumerate() {
                    if string_field_structs.contains(&param.base) {
                        if param.pointer || param.array_len.is_some() {
                            let adjacent_count = param_index
                                .checked_sub(1)
                                .and_then(|index| params.get(index))
                                .filter(|count| {
                                    count.base == "size_t"
                                        && !count.pointer
                                        && count.array_len.is_none()
                                })
                                .or_else(|| {
                                    params.get(param_index + 1).filter(|count| {
                                        count.base == "size_t"
                                            && !count.pointer
                                            && count.array_len.is_none()
                                    })
                                });
                            if let Some(count) =
                                adjacent_count.filter(|_| param.array_len.is_none())
                            {
                                return Err(ParseError(format!(
                                    "foreign function `{name}` parameters `{}` and `{}` form \
                                     an array of string-field boundary struct `{}`; arrays of \
                                     string-field structs have no boundary lowering",
                                    count.name, param.name, param.base
                                )));
                            }
                            pointer_lowered.insert(param.base.clone());
                        } else {
                            let position = if param.array_len.is_some() {
                                "as an array"
                            } else {
                                "by value"
                            };
                            return Err(ParseError(format!(
                                "foreign function `{name}` parameter `{}` passes \
                                 string-field boundary struct `{}` {position}; only a \
                                 direct pointer parameter has a string-field lowering",
                                param.name, param.base
                            )));
                        }
                    }
                    if matches!(registry.get(&param.base), Some(Kind::FnPtr)) {
                        return Err(ParseError(format!(
                            "foreign function `{name}` parameter `{}` uses callback typedef \
                             `{}` directly; callbacks are bindable only as mirrored struct \
                             fields",
                            param.name, param.base
                        )));
                    }
                }
            }
            Decl::FnPtr { name, ret, params } => {
                if string_field_structs.contains(&ret.base) {
                    return Err(ParseError(format!(
                        "callback typedef `{name}` returns string-field boundary struct `{}`; \
                         callback aggregate positions have no string-field lowering",
                        ret.base
                    )));
                }
                if let Some(param) = params
                    .iter()
                    .find(|param| string_field_structs.contains(&param.base))
                {
                    return Err(ParseError(format!(
                        "callback typedef `{name}` parameter `{}` uses string-field boundary \
                         struct `{}`; callback aggregate positions have no string-field lowering",
                        param.name, param.base
                    )));
                }
            }
            Decl::Enum { .. } | Decl::Handle { .. } => {}
        }
    }
    // §32 widens the direct §28 owner set to every string owner reached
    // recursively from a script→C position through embedding or a collapsed-
    // pair element. §33 adds boundary-struct pointer members to the same
    // traversal. Keep collecting the direct owners so the standing audit
    // below still proves that no mirror-visible string field exists without
    // a call-site lowering. One view serves every parameter (core
    // principle 15).
    let view = crate::read_lowering::HeaderStructs::new(parsed, registry);
    for decl in &parsed.decls {
        let Decl::Func { params, .. } = decl else {
            continue;
        };
        for param in params {
            let root = if (param.pointer || param.array_len.is_some())
                && matches!(
                    registry.get(&param.base),
                    Some(Kind::Boundary | Kind::ArrayPairStruct(_))
                ) {
                Some(param.base.as_str())
            } else if !param.pointer && param.array_len.is_none() {
                match registry.get(&param.base) {
                    Some(Kind::ArrayPair(element) | Kind::ArrayPairStruct(element)) => {
                        Some(element.as_str())
                    }
                    _ => None,
                }
            } else {
                None
            };
            if let Some(root) = root {
                // The §28/§30 validation scope, not the pass decision: the
                // root holds a string view or a pair below it.
                let holds_lowered_member = view.holds_view_or_pair(root);
                if holds_lowered_member {
                    validate_lowerable_boundary_aggregate(
                        parsed,
                        registry,
                        root,
                        root,
                        &mut HashSet::new(),
                    )?;
                }
                collect_recursive_string_owners(
                    parsed,
                    registry,
                    root,
                    &string_field_structs,
                    &mut pointer_lowered,
                    &mut HashSet::new(),
                )?;
            }
        }
    }
    for owner in &string_field_structs {
        if !pointer_lowered.contains(owner) {
            let field = parsed.decls.iter().find_map(|decl| match decl {
                Decl::Struct { name, fields } if name == owner => fields
                    .iter()
                    .find(|field| matches!(registry.get(&field.base), Some(Kind::StringView))),
                _ => None,
            });
            return Err(ParseError(format!(
                "string-field boundary struct `{owner}` field `{}` is mirror-visible but \
                 the struct is not passed through any foreign pointer parameter; no \
                 string-field lowering exists for this construct",
                field.map_or("<unknown>", |field| field.name.as_str())
            )));
        }
    }
    Ok(())
}

/// Proves that an aggregate nested in the §28 scratch construction has a
/// write-direction lowering (§32/§33). Absorbed strings, collapsed pairs,
/// and boundary-struct pointer members recurse. Fixed arrays of structs
/// use their element pass (compiler.md §326 rule 4).
/// An absorbed descriptor aggregate remains fail-loud at the
/// innermost unsupported member. The pass decision rejects a struct cycle
/// (§187 rule 9), so this walk visits each struct once (§187 rule 15).
fn validate_lowerable_boundary_aggregate(
    parsed: &Parsed,
    registry: &HashMap<String, Kind>,
    root: &str,
    aggregate: &str,
    visited: &mut HashSet<String>,
) -> Result<(), ParseError> {
    #[cfg(test)]
    crate::graph_test::CALLS.set(crate::graph_test::CALLS.get() + 1);
    if !visited.insert(aggregate.to_string()) {
        return Ok(());
    }
    let fields = parsed.decls.iter().find_map(|decl| match decl {
        Decl::Struct { name, fields } if name == aggregate => Some(fields.as_slice()),
        _ => None,
    });
    let Some(fields) = fields else {
        return Err(ParseError(format!(
            "boundary scratch root `{root}` reaches aggregate `{aggregate}`, but its \
             declaration is unavailable for recursive C-layout validation"
        )));
    };
    let pairs = embedded_array_pairs(aggregate, fields, registry)?;
    for (index, field) in fields.iter().enumerate() {
        // compiler.md §326 rule 4: visit each fixed array element type.
        if field.array_len.is_some() {
            if matches!(registry.get(&field.base), Some(Kind::Boundary)) {
                validate_lowerable_boundary_aggregate(
                    parsed,
                    registry,
                    root,
                    &field.base,
                    visited,
                )?;
            }
            continue;
        }
        if pairs.count_idx.contains(&index) {
            continue;
        }
        if pairs.ptr_elem.contains_key(&index) {
            // §187 rules 9 and 15: the pass decision rejects a cycle that
            // a call must build, and passes a `const` cycle that copies its
            // bytes; this walk visits each struct once.
            if matches!(
                registry.get(&field.base),
                Some(Kind::Boundary | Kind::ArrayPairStruct(_))
            ) {
                validate_lowerable_boundary_aggregate(
                    parsed,
                    registry,
                    root,
                    &field.base,
                    visited,
                )?;
            }
            continue;
        }
        if field.pointer {
            if matches!(
                registry.get(&field.base),
                Some(Kind::Boundary | Kind::ArrayPairStruct(_))
            ) {
                validate_lowerable_boundary_aggregate(
                    parsed,
                    registry,
                    root,
                    &field.base,
                    visited,
                )?;
            }
            continue;
        }
        match registry.get(&field.base) {
            Some(Kind::StringView) => {}
            Some(Kind::ArrayPair(_) | Kind::ArrayPairStruct(_)) => {
                return Err(ParseError(format!(
                    "boundary scratch root `{root}` recursively reaches `{aggregate}.{}` \
                     which is an absorbed descriptor aggregate and has no write-direction \
                     struct-field lowering",
                    field.name
                )));
            }
            Some(Kind::Boundary) => {
                validate_lowerable_boundary_aggregate(parsed, registry, root, &field.base, visited)?
            }
            // §187 rules 8 and 15: the scratch build lowers a callback field.
            Some(Kind::FnPtr | Kind::Enum | Kind::Handle | Kind::Alias | Kind::External)
            | Some(Kind::CEnum(_))
            | None => {}
        }
    }
    // compiler.md §269 rule 1: retain the visited set for this query.
    Ok(())
}

/// Adds every direct string-field struct reached through recursively lowered
/// by-value aggregates, collapsed-pair element positions, and boundary-
/// struct pointer members. The traversal uses the exact pair recognizer used
/// by emission, extending both §30 audits through every §33 axis instead of
/// maintaining a second approximation.
fn collect_recursive_string_owners(
    parsed: &Parsed,
    registry: &HashMap<String, Kind>,
    aggregate: &str,
    direct_string_owners: &HashSet<String>,
    lowered: &mut HashSet<String>,
    visited: &mut HashSet<String>,
) -> Result<(), ParseError> {
    #[cfg(test)]
    crate::graph_test::CALLS.set(crate::graph_test::CALLS.get() + 1);
    if !visited.insert(aggregate.to_string()) {
        return Ok(());
    }
    if direct_string_owners.contains(aggregate) {
        lowered.insert(aggregate.to_string());
    }
    let fields = parsed.decls.iter().find_map(|decl| match decl {
        Decl::Struct { name, fields } if name == aggregate => Some(fields.as_slice()),
        _ => None,
    });
    let Some(fields) = fields else {
        // compiler.md §269 rule 1: retain the visited set for this query.
        return Ok(());
    };
    let pairs = embedded_array_pairs(aggregate, fields, registry)?;
    for (index, field) in fields.iter().enumerate() {
        let pair_element = pairs.ptr_elem.contains_key(&index);
        let embedded_value = !field.pointer
            && matches!(
                registry.get(&field.base),
                Some(Kind::Boundary | Kind::ArrayPairStruct(_))
            );
        let pointer_member = field.pointer
            && field.array_len.is_none()
            && !pair_element
            && matches!(
                registry.get(&field.base),
                Some(Kind::Boundary | Kind::ArrayPairStruct(_))
            );
        if (pair_element || embedded_value || pointer_member)
            && matches!(
                registry.get(&field.base),
                Some(Kind::Boundary | Kind::ArrayPairStruct(_))
            )
        {
            collect_recursive_string_owners(
                parsed,
                registry,
                &field.base,
                direct_string_owners,
                lowered,
                visited,
            )?;
        }
    }
    // compiler.md §269 rule 1: retain the visited set for this query.
    Ok(())
}

/// Emits fixed-shape, tsc-clean provenance comments. A header with a
/// foreign function, an external, or a CEnum mapping emits the header
/// record and every record below it. A declaration-only header has no C
/// names for either execution tier to recover, so it emits only the
/// `@subscript-c-member` records of its structs (§187 rule 3).
fn emit_provenance(
    parsed: &Parsed,
    registry: &HashMap<String, Kind>,
    reachable_callbacks: &HashSet<String>,
    explicit_lifetimes: &HashSet<String>,
    completions: &HashMap<String, crate::completion::ResultType>,
    include_spelling: &str,
) -> Result<Option<String>, ParseError> {
    if parsed.externals.is_empty()
        && parsed.cenums.is_empty()
        && !parsed
            .decls
            .iter()
            .any(|decl| matches!(decl, Decl::Func { .. }))
    {
        let mut records = Vec::new();
        for decl in &parsed.decls {
            if let Decl::Struct { name, fields } = decl {
                emit_member_provenance(name, fields, registry, &mut records)?;
            }
        }
        return Ok((!records.is_empty()).then(|| records.join("\n")));
    }

    let mut records = vec![format!(
        "// @subscript-c-header include={}",
        quoted(include_spelling)
    )];
    for external in &parsed.externals {
        records.push(format!(
            "// @subscript-c-external type={}",
            quoted(external)
        ));
    }
    for mapping in &parsed.cenums {
        records.push(format!(
            "// @subscript-c-cenum typedef={} alias={}",
            quoted(&mapping.typedef_name),
            quoted(&mapping.alias)
        ));
    }
    for decl in &parsed.decls {
        match decl {
            Decl::FnPtr { name, params, .. } if reachable_callbacks.contains(name) => {
                let view = &params
                    .first()
                    .ok_or_else(|| ParseError(format!("callback `{name}` has no view parameter")))?
                    .base;
                let fields = parsed
                    .decls
                    .iter()
                    .find_map(|decl| match decl {
                        Decl::Struct { name, fields } if name == view => Some(fields),
                        _ => None,
                    })
                    .ok_or_else(|| {
                        ParseError(format!("callback `{name}` has no view aggregate `{view}`"))
                    })?;
                let [data, len] = fields.as_slice() else {
                    return Err(ParseError(format!(
                        "callback `{name}` view `{view}` must have two members"
                    )));
                };
                records.push(format!(
                    "// @subscript-c-callback typedef={} aggregate={} data={} len={}",
                    quoted(name),
                    quoted(view),
                    quoted(&data.name),
                    quoted(&len.name)
                ));
            }
            Decl::Struct { name, fields } => {
                // §111 rule 1: one directive for each selected aggregate, at
                // the position of its C struct declaration.
                if explicit_lifetimes.contains(name) {
                    records.push(format!(
                        "// @subscript-c-callback-lifetime aggregate={}",
                        quoted(name)
                    ));
                }
                emit_member_provenance(name, fields, registry, &mut records)?;
            }
            Decl::Func { name, params, .. } => {
                let visible = if let Some(result) = completions.get(name) {
                    records.push(format!(
                        "// @subscript-c-completion function={} result={}",
                        quoted(name),
                        quoted(&result.c)
                    ));
                    &params[..params.len() - 1]
                } else {
                    params.as_slice()
                };
                emit_parameter_provenance(name, visible, parsed, registry, &mut records)?;
                emit_pointer_parameter_provenance(name, visible, registry, &mut records);
            }
            Decl::Enum { .. } | Decl::FnPtr { .. } | Decl::Handle { .. } => {}
        }
    }
    Ok(Some(records.join("\n")))
}

/// Adds one `@subscript-c-parameter` record for each struct-pointer
/// parameter and each array parameter (compiler.md §324 rule 3).
/// The mirror type spells `T *` and `const T *` alike, so the
/// record carries the `const` (§187 rule 3). The checker counts a pointer
/// parameter with no record as non-`const`.
fn emit_pointer_parameter_provenance(
    function: &str,
    params: &[CField],
    registry: &HashMap<String, Kind>,
    records: &mut Vec<String>,
) {
    for param in params {
        if param.array_len.is_some()
            || (param.pointer
                && matches!(
                    registry.get(&param.base),
                    Some(Kind::Boundary | Kind::ArrayPairStruct(_) | Kind::External)
                ))
        {
            records.push(format!(
                "// @subscript-c-parameter function={} parameter={} const={}",
                quoted(function),
                quoted(&param.name),
                param.is_const
            ));
        }
    }
}

/// Adds one `@subscript-c-member` record for each struct-pointer member,
/// each pair of struct elements, and each pair of `CEnum` elements (§187
/// rule 11) of an emitted boundary struct. The
/// mirror type spells `T *` and `const T *` alike, so the record carries
/// the `const` (§187 rule 3). The checker counts a member with no record
/// as mutable.
fn emit_member_provenance(
    owner: &str,
    fields: &[CField],
    registry: &HashMap<String, Kind>,
    records: &mut Vec<String>,
) -> Result<(), ParseError> {
    if !matches!(
        registry.get(owner),
        Some(Kind::Boundary | Kind::ArrayPairStruct(_))
    ) {
        return Ok(());
    }
    let pairs = embedded_array_pairs(owner, fields, registry)?;
    for (index, field) in fields.iter().enumerate() {
        let target = matches!(
            registry.get(&field.base),
            Some(Kind::Boundary | Kind::ArrayPairStruct(_) | Kind::External)
        );
        let pair = pairs.ptr_elem.contains_key(&index);
        let pointer = field.pointer && field.array_len.is_none() && !pair;
        let validated = pair && matches!(registry.get(&field.base), Some(Kind::CEnum(_)));
        if pair || (target && pointer) || validated {
            records.push(format!(
                "// @subscript-c-member aggregate={} member={} const={}",
                quoted(owner),
                quoted(&field.name),
                field.is_const
            ));
            if pair {
                let pointer_first = fields.get(index + 1).is_some_and(|count| {
                    embedded_count_element_name(&count.name) == Some(field.name.as_str())
                        || (fields.len() == 2 && count.name == "count")
                });
                let order = if pointer_first {
                    "pointer-first"
                } else {
                    "count-first"
                };
                if let Some(record) = records.last_mut() {
                    record.push_str(&format!(" order={order}"));
                }
            }
        }
    }
    Ok(())
}

/// Adds provenance for each standalone descriptor or string view absorbed
/// from one foreign-function parameter list.
fn emit_parameter_provenance(
    owner_name: &str,
    params: &[CField],
    parsed: &Parsed,
    registry: &HashMap<String, Kind>,
    records: &mut Vec<String>,
) -> Result<(), ParseError> {
    let parameter_pairs = parameter_array_pairs("foreign function", owner_name, params, registry)?;
    for (index, param) in params.iter().enumerate() {
        if parameter_pairs.count_idx.contains(&index) {
            continue;
        }
        if parameter_pairs.ptr_elem.contains_key(&index) {
            records.push(format!(
                "// @subscript-c-scalar-pair function={} parameter={} element={} const={}",
                quoted(owner_name),
                quoted(&param.name),
                quoted(&param.base),
                param.is_const,
            ));
            continue;
        }
        match registry.get(&param.base) {
            Some(Kind::ArrayPairStruct(_)) if param.pointer => {}
            Some(Kind::ArrayPair(_) | Kind::ArrayPairStruct(_)) => {
                let element = first_struct_field(parsed, &param.base).ok_or_else(|| {
                    ParseError(format!(
                        "descriptor provenance for `{}.{}` lost C struct `{}`",
                        owner_name, param.name, param.base
                    ))
                })?;
                records.push(format!(
                    "// @subscript-c-descriptor function={} parameter={} aggregate={} element={} const={}",
                    quoted(owner_name),
                    quoted(&param.name),
                    quoted(&param.base),
                    quoted(&element.base),
                    element.is_const,
                ));
            }
            Some(Kind::StringView) => {
                records.push(format!(
                    "// @subscript-c-string-view function={} parameter={} aggregate={}",
                    quoted(owner_name),
                    quoted(&param.name),
                    quoted(&param.base),
                ));
            }
            Some(
                Kind::Enum
                | Kind::Handle
                | Kind::FnPtr
                | Kind::Boundary
                | Kind::Alias
                | Kind::External
                | Kind::CEnum(_),
            )
            | None => {}
        }
    }
    Ok(())
}

/// Rejects callback typedefs the runtime's sole C-ABI trampoline cannot
/// serve. The first parameter must be a by-value classified string view,
/// followed by exactly two `void*` userdata slots, and the return is void.
fn validate_callback_shapes(
    parsed: &Parsed,
    registry: &HashMap<String, Kind>,
    reachable_callbacks: &HashSet<String>,
) -> Result<(), ParseError> {
    for decl in &parsed.decls {
        let Decl::FnPtr { name, ret, params } = decl else {
            continue;
        };
        if !reachable_callbacks.contains(name) {
            continue;
        }
        let returns_void = ret.base == "void" && !ret.pointer && ret.array_len.is_none();
        let has_string_view = params.first().is_some_and(|param| {
            !param.pointer
                && param.array_len.is_none()
                && matches!(registry.get(&param.base), Some(Kind::StringView))
        });
        let has_two_userdata = params.len() == 3
            && params[1..]
                .iter()
                .all(|param| param.base == "void" && param.pointer && param.array_len.is_none());
        if !(returns_void && has_string_view && has_two_userdata) {
            return Err(ParseError(format!(
                "callback typedef `{name}` has an unsupported signature; \
                 the supported shape is `void Callback(StringView message, \
                 void *userdata1, void *userdata2)`"
            )));
        }
    }
    Ok(())
}

/// Returns the function-pointer typedefs that can cross the mirrored
/// boundary through a field of an emitted struct. Direct foreign-function
/// parameters and returns were rejected before this walk. Unreferenced
/// host-only hooks are not part of the mirror.
fn reachable_callbacks(parsed: &Parsed, registry: &HashMap<String, Kind>) -> HashSet<String> {
    let callback_names: HashSet<&str> = parsed
        .decls
        .iter()
        .filter_map(|decl| match decl {
            Decl::FnPtr { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    let mut reachable = HashSet::new();
    for decl in &parsed.decls {
        match decl {
            Decl::Struct { name, fields }
                if !matches!(
                    registry.get(name),
                    Some(Kind::ArrayPair(_) | Kind::StringView)
                ) =>
            {
                for field in fields {
                    if callback_names.contains(field.base.as_str()) {
                        reachable.insert(field.base.clone());
                    }
                }
            }
            Decl::Func { .. } => {}
            Decl::Enum { .. } | Decl::FnPtr { .. } | Decl::Handle { .. } | Decl::Struct { .. } => {}
        }
    }
    reachable
}

/// Returns the pointer field of a classified two-field descriptor struct.
fn first_struct_field<'a>(parsed: &'a Parsed, name: &str) -> Option<&'a CField> {
    parsed.decls.iter().find_map(|decl| match decl {
        Decl::Struct {
            name: struct_name,
            fields,
        } if struct_name == name => fields.first(),
        _ => None,
    })
}

/// Quotes one directive value with JSON-compatible escaping.
fn quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch < '\u{20}' => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

/// Builds the name→role registry from the declarations and scalar aliases.
pub(super) fn classify(parsed: &Parsed) -> HashMap<String, Kind> {
    let mut reg = HashMap::new();
    for decl in &parsed.decls {
        match decl {
            Decl::Enum { name, .. } => {
                if let Some(mapping) = parsed
                    .cenums
                    .iter()
                    .find(|mapping| mapping.typedef_name == *name)
                {
                    reg.insert(name.clone(), Kind::CEnum(mapping.alias.clone()));
                } else {
                    reg.insert(name.clone(), Kind::Enum);
                }
            }
            Decl::Handle { name } => {
                reg.insert(name.clone(), Kind::Handle);
            }
            Decl::FnPtr { name, .. } => {
                reg.insert(name.clone(), Kind::FnPtr);
            }
            Decl::Struct { name, fields } => {
                reg.insert(name.clone(), classify_struct(fields));
            }
            Decl::Func { .. } => {}
        }
    }
    // compiler.md §325 rule 8: a descriptor used through a pointer needs a struct mirror.
    let wrappers: HashSet<String> = parsed
        .decls
        .iter()
        .flat_map(|decl| match decl {
            Decl::Func { params, .. } => params
                .iter()
                .filter(|field| field.pointer)
                .map(|field| field.base.clone())
                .collect::<Vec<_>>(),
            Decl::Struct { fields, .. } => fields
                .iter()
                .filter(|field| field.pointer)
                .map(|field| field.base.clone())
                .collect(),
            _ => Vec::new(),
        })
        .filter(|name| matches!(reg.get(name), Some(Kind::ArrayPair(_))))
        .collect();
    for name in wrappers {
        let Some(Decl::Struct { fields, .. }) = parsed
            .decls
            .iter()
            .find(|decl| matches!(decl, Decl::Struct { name: owner, .. } if owner == &name))
        else {
            continue;
        };
        if fields[1].name != "count"
            && embedded_count_element_name(&fields[1].name) != Some(fields[0].name.as_str())
        {
            continue;
        }
        if let Some(Kind::ArrayPair(element)) = reg.get(&name) {
            reg.insert(name, Kind::ArrayPairStruct(element.clone()));
        }
    }
    // A scalar typedef alias resolves to its own name at use sites (the
    // emitted `type X = <scalar>` alias). Only aliases whose typedef chain
    // bottoms out in a mapped integer are registered; others are left
    // unmapped so a use site fails loud (§14.1).
    for alias in &parsed.aliases {
        if let Some(mapping) = parsed
            .cenums
            .iter()
            .find(|mapping| mapping.typedef_name == alias.name)
        {
            reg.insert(alias.name.clone(), Kind::CEnum(mapping.alias.clone()));
        } else if alias_scalar(alias).is_some() {
            reg.insert(alias.name.clone(), Kind::Alias);
        }
    }
    for external in &parsed.externals {
        reg.insert(external.clone(), Kind::External);
    }
    reg
}

/// A two-field `{ P*; size_t; }` struct is a string view when `P` is a
/// `const char`, a scalar `(pointer, count)` array-pair descriptor when `P`
/// is a `const` scalar, or a boundary-struct array-pair descriptor when `P`
/// is a named struct (§14.5). For a struct element the pointer may be const
/// (a borrow) or non-const (a callee-written out-array, §14.3) — both map
/// to `T[]`, since the marshaling is identical and const-ness is the C
/// callee's concern. Everything else is a boundary struct (embedded array
/// pairs inside it are collapsed field-by-field at emission, not here —
/// §13.2).
fn classify_struct(fields: &[CField]) -> Kind {
    if fields.len() == 2
        && fields[0].pointer
        && fields[0].array_len.is_none()
        && !fields[1].pointer
        && fields[1].base == "size_t"
    {
        // Const scalar / char descriptor (const borrow, §12).
        if fields[0].is_const {
            if is_plain_char(&fields[0].base) {
                return Kind::StringView;
            }
            if let Some(elem) = lang_scalar(&fields[0].base) {
                return Kind::ArrayPair(elem.to_string());
            }
        }
        // Named-struct element → a boundary-struct array pair (§14.5); the
        // element spelling is the struct's own name. `void` is not an
        // element type (an untyped bulk pointer takes the §13.2 facade).
        if lang_scalar(&fields[0].base).is_none()
            && !is_plain_char(&fields[0].base)
            && fields[0].base != "void"
        {
            return Kind::ArrayPair(fields[0].base.clone());
        }
    }
    Kind::Boundary
}

/// The language spelling of a flag typedef's element scalar, when the
/// alias is over a mapped scalar; `None` otherwise (that alias is skipped).
fn flag_alias_scalar(alias: &Alias) -> Option<&'static str> {
    alias_scalar(alias)
}

/// Resolves a scalar typedef alias to its language sized type by
/// following its typedef chain to the first spelling that maps (§14.1):
/// `typedef uint32_t B; typedef B X;` resolves `X` to `u32`. A chain that
/// never reaches a mapped integer resolves to `None` (unregistered → its
/// use site fails loud). The immediate underlying is checked first, then
/// each deeper link, so a stdint spelling (`int64_t`, `size_t`) is honored
/// before its target-dependent canonical builtin (`long`, `unsigned long`)
/// which is deliberately unmapped.
fn alias_scalar(alias: &Alias) -> Option<&'static str> {
    if let Some(s) = lang_scalar(&alias.underlying) {
        return Some(s);
    }
    alias.chain.iter().find_map(|s| lang_scalar(s))
}

/// Descriptor-embedded `(count, pointer)` array pairs within a struct or
/// function parameter list: pointer indices mapped to language element
/// spellings, and count indices elided from the mirror.
#[derive(Default)]
pub(super) struct EmbeddedPairs {
    /// Pointer field index → element spelling (`u32`, an enum/class name, …).
    pub(super) ptr_elem: HashMap<usize, String>,
    /// Count field indices to omit from the mirror.
    pub(super) count_idx: HashSet<usize>,
}

/// Recognizes adjacent struct pairs in either C order (compiler.md §325 rule 8).
/// A named count uses `<n>Count` or `<n>_count`; a two-field descriptor can use `count`.
/// The count has type `size_t`. The mirror elides it and spells the pointer as `T[]`.
/// Non-adjacent halves, unmatched names, and unsupported elements fail before emission.
pub(super) fn embedded_array_pairs(
    owner: &str,
    fields: &[CField],
    reg: &HashMap<String, Kind>,
) -> Result<EmbeddedPairs, ParseError> {
    let mut pairs = EmbeddedPairs::default();
    for (count_index, count) in fields.iter().enumerate() {
        if count.pointer || count.array_len.is_some() {
            continue;
        }
        let descriptor_name =
            (fields.len() == 2 && count_index == 1 && count.name == "count" && fields[0].pointer)
                .then_some(fields[0].name.as_str());
        let Some(element_name) = embedded_count_element_name(&count.name).or(descriptor_name)
        else {
            continue;
        };
        let matching_pointer = fields
            .iter()
            .enumerate()
            .find(|(_, field)| field.pointer && field.name == element_name);
        let immediate_pointer = fields.get(count_index + 1).filter(|field| field.pointer);
        let Some((pointer_index, ptr)) = matching_pointer else {
            if let Some(ptr) = immediate_pointer {
                return Err(ParseError(format!(
                    "struct `{owner}` fields `{}` and `{}` form an adjacent count/pointer \
                     shape but their names do not collapse (`{}` requires pointer field \
                     `{element_name}`); refusing to emit a bare count beside a nullable \
                     pointer mirror",
                    count.name, ptr.name, count.name
                )));
            }
            // A count-looking scalar without a matching pointer is still a
            // legitimate ordinary field. The hard rule begins once both
            // named halves exist.
            continue;
        };
        if count.base != "size_t" {
            return Err(ParseError(format!(
                "struct `{owner}` fields `{}` and `{}` form a count/pointer pair but the \
                 count type is `{}` instead of `size_t`; this adjacency has no lowering",
                count.name, ptr.name, count.base
            )));
        }
        if pointer_index.abs_diff(count_index) != 1 || ptr.array_len.is_some() {
            return Err(ParseError(format!(
                "struct `{owner}` fields `{}` and `{}` form a count/pointer pair but are not \
                 the supported adjacent count-first shape; refusing to emit a bare count \
                 beside a nullable pointer mirror",
                count.name, ptr.name
            )));
        }
        let elem = if let Some(scalar) = lang_scalar(&ptr.base) {
            scalar.to_string()
        } else {
            match reg.get(&ptr.base) {
                Some(Kind::Enum | Kind::Boundary | Kind::ArrayPairStruct(_)) => ptr.base.clone(),
                Some(Kind::CEnum(alias)) => alias.clone(),
                Some(Kind::Handle | Kind::External) if ptr.is_const => ptr.base.clone(),
                _ => {
                    return Err(ParseError(format!(
                        "struct `{owner}` fields `{}` and `{}` form an adjacent count/pointer \
                         pair with unsupported element `{}`; only lang_scalar scalars, \
                         registered enums, registered boundary structs, and registered opaque \
                         handles have a lowering; handles are input-only and require `const H*`",
                        count.name, ptr.name, ptr.base
                    )));
                }
            }
        };
        pairs.count_idx.insert(count_index);
        pairs.ptr_elem.insert(pointer_index, elem);
    }
    Ok(pairs)
}

/// Element field name implied by one supported count spelling.
fn embedded_count_element_name(count: &str) -> Option<&str> {
    count
        .strip_suffix("Count")
        .filter(|name| !name.is_empty())
        .or_else(|| count.strip_suffix("_count").filter(|name| !name.is_empty()))
}

/// Recognizes the §27/§34 array-pair shape in a function parameter list:
/// `size_t <n>Count` immediately followed by `[const] E* <n>`. A
/// [`lang_scalar`] `E` supports both §27 directions; a registered opaque
/// handle supports only §34's `const H*` input direction. Only the exact
/// `<n>Count` spelling is part of the parameter rule.
///
/// Like [`embedded_array_pairs`], this recognizer is total for pair-looking
/// positions. Registered enum/boundary elements are rejected explicitly:
/// struct-level pairs have a lowering, but committing their direct-parameter
/// direction and recursive writeback semantics is outside §34. Unsupported,
/// mismatched, wrong-width, and non-adjacent shapes fail before a bare count
/// plus nullable pointer can reach the mirror.
fn parameter_array_pairs(
    owner_kind: &str,
    owner: &str,
    params: &[CField],
    reg: &HashMap<String, Kind>,
) -> Result<EmbeddedPairs, ParseError> {
    let mut pairs = EmbeddedPairs::default();
    for (count_index, count) in params.iter().enumerate() {
        if count.pointer || count.array_len.is_some() {
            continue;
        }
        let Some(element_name) = count
            .name
            .strip_suffix("Count")
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        let matching_pointer = params
            .iter()
            .enumerate()
            .find(|(_, param)| param.pointer && param.name == element_name);
        let immediate_pointer = params.get(count_index + 1).filter(|param| param.pointer);
        let Some((pointer_index, ptr)) = matching_pointer else {
            if let Some(ptr) = immediate_pointer {
                return Err(ParseError(format!(
                    "{owner_kind} `{owner}` parameters `{}` and `{}` form an adjacent \
                     count/pointer shape but their names do not collapse (`{}` requires \
                     pointer parameter `{element_name}`); refusing to emit a bare count \
                     beside a nullable pointer mirror",
                    count.name, ptr.name, count.name
                )));
            }
            continue;
        };
        if count.base != "size_t" {
            return Err(ParseError(format!(
                "{owner_kind} `{owner}` parameters `{}` and `{}` form a count/pointer \
                 pair but the count type is `{}` instead of `size_t`; this adjacency has \
                 no lowering",
                count.name, ptr.name, count.base
            )));
        }
        if pointer_index != count_index + 1 || ptr.array_len.is_some() {
            return Err(ParseError(format!(
                "{owner_kind} `{owner}` parameters `{}` and `{}` form a count/pointer \
                 pair but are not the supported adjacent count-first shape; refusing to \
                 emit a bare count beside a nullable pointer mirror",
                count.name, ptr.name
            )));
        }
        let elem = if let Some(scalar) = lang_scalar(&ptr.base) {
            scalar.to_string()
        } else if matches!(reg.get(&ptr.base), Some(Kind::Handle | Kind::External)) && ptr.is_const
        {
            ptr.base.clone()
        } else {
            let supported = match reg.get(&ptr.base) {
                Some(Kind::Handle | Kind::External) => {
                    "registered opaque handles are input-only and require `const H*`"
                }
                Some(Kind::Enum | Kind::Boundary | Kind::ArrayPairStruct(_)) => {
                    "registered enum and boundary-struct pairs are supported only at \
                     struct level; direct parameter pairs have no lowering"
                }
                _ => {
                    "only lang_scalar scalars and const registered opaque handles have a \
                     direct parameter-pair lowering"
                }
            };
            return Err(ParseError(format!(
                "{owner_kind} `{owner}` parameters `{}` and `{}` form an adjacent \
                 count/pointer pair with unsupported element `{}`; {supported}; refusing \
                 to emit a bare count beside a nullable pointer mirror",
                count.name, ptr.name, ptr.base
            )));
        };
        pairs.count_idx.insert(count_index);
        pairs.ptr_elem.insert(pointer_index, elem);
    }
    Ok(pairs)
}

fn emit_enum(name: &str, members: &[(String, i64)]) -> String {
    let mut s = format!("declare enum {name} {{\n");
    for (member, value) in members {
        s.push_str(&format!("  {member} = {value},\n"));
    }
    s.push('}');
    s
}

fn emit_handle(name: &str) -> String {
    // Branded empty interface: a phantom `never` property with a
    // per-handle-unique name makes distinct handles non-cross-assignable
    // under tsc, and no value can inhabit it (opaque). `unique symbol`
    // is not permitted on interface properties (tsc TS1332), so a named
    // `never` brand is used instead.
    format!("interface {name} {{\n  readonly __sub_handle_{name}: never;\n}}")
}

fn emit_fn_ptr(
    name: &str,
    ret: &CField,
    params: &[CField],
    reg: &HashMap<String, Kind>,
) -> Result<String, ParseError> {
    Ok(format!(
        "type {name} = ({}) => {};",
        param_sig("callback typedef", name, params, reg)?,
        map_use(ret, reg)?
    ))
}

fn emit_struct(
    name: &str,
    fields: &[CField],
    reg: &HashMap<String, Kind>,
) -> Result<String, ParseError> {
    let pairs = embedded_array_pairs(name, fields, reg)?;
    let mut s = format!("declare class {name} {{\n");
    let mut ctor: Vec<String> = Vec::new();
    for (i, f) in fields.iter().enumerate() {
        if pairs.count_idx.contains(&i) {
            continue;
        }
        let ty = match pairs.ptr_elem.get(&i) {
            Some(elem) => format!("{elem}[]"),
            None => map_use(f, reg)?,
        };
        s.push_str(&format!("  {}: {};\n", f.name, ty));
        ctor.push(format!("{}: {}", f.name, ty));
    }
    s.push_str(&format!("  constructor({});\n", ctor.join(", ")));
    s.push('}');
    Ok(s)
}

fn emit_func(
    name: &str,
    ret: &CField,
    params: &[CField],
    reg: &HashMap<String, Kind>,
) -> Result<String, ParseError> {
    Ok(format!(
        "declare function {name}({}): {};",
        param_sig("foreign function", name, params, reg)?,
        map_use(ret, reg)?
    ))
}

fn param_sig(
    owner_kind: &str,
    owner: &str,
    params: &[CField],
    reg: &HashMap<String, Kind>,
) -> Result<String, ParseError> {
    let pairs = parameter_array_pairs(owner_kind, owner, params, reg)?;
    let mut out = Vec::with_capacity(params.len());
    for (index, p) in params.iter().enumerate() {
        if pairs.count_idx.contains(&index) {
            continue;
        }
        let ty = match pairs.ptr_elem.get(&index) {
            Some(elem) => format!("{elem}[]"),
            None => map_use(p, reg)?,
        };
        out.push(format!("{}: {ty}", p.name));
    }
    Ok(out.join(", "))
}

/// Maps a C field/parameter/return type to its language boundary type
/// (Q13, §31.2, §35).
fn map_use(f: &CField, reg: &HashMap<String, Kind>) -> Result<String, ParseError> {
    if f.nullable
        && !f.pointer
        && f.array_len.is_none()
        && matches!(reg.get(&f.base), Some(Kind::Handle | Kind::External))
    {
        return Ok(format!("{} | null", f.base));
    }
    if let Some(n) = f.array_len {
        return Ok(format!("FixedArray<{}, {}>", map_element(&f.base, reg)?, n));
    }
    if f.pointer {
        if f.base == "void" {
            return Ok("object | null".to_string());
        }
        let name = if matches!(reg.get(&f.base), Some(Kind::ArrayPairStruct(_))) {
            f.base.clone()
        } else {
            map_named(&f.base, reg)?
        };
        return Ok(format!("{name} | null"));
    }
    if f.base == "void" {
        return Ok("void".to_string());
    }
    if let Some(scalar) = lang_scalar(&f.base) {
        return Ok(scalar.to_string());
    }
    map_named(&f.base, reg)
}

/// Maps a by-value named type to its language spelling per its role.
/// Fails loud on an unregistered name (§13.2): never emits a literal
/// unknown spelling into the mirror.
fn map_named(base: &str, reg: &HashMap<String, Kind>) -> Result<String, ParseError> {
    match reg.get(base) {
        Some(Kind::ArrayPair(elem) | Kind::ArrayPairStruct(elem)) => {
            let element = match reg.get(elem) {
                Some(Kind::CEnum(alias)) => alias,
                _ => elem,
            };
            Ok(format!("{element}[]"))
        }
        Some(Kind::StringView) => Ok("string".to_string()),
        Some(Kind::CEnum(alias)) => Ok(alias.clone()),
        // Enum, FnPtr, Handle, Boundary, Alias all use their declared name.
        Some(_) => Ok(base.to_string()),
        None => Err(unmapped(base)),
    }
}

/// Maps a fixed-array element type (scalar, or a named by-value type).
fn map_element(base: &str, reg: &HashMap<String, Kind>) -> Result<String, ParseError> {
    match lang_scalar(base) {
        Some(s) => Ok(s.to_string()),
        None => map_named(base, reg),
    }
}

/// The fail-loud error for a boundary use site naming an unmapped C type.
fn unmapped(base: &str) -> ParseError {
    if base == "char" {
        return ParseError(
            "plain `char` has target-dependent signedness; bindgen does not infer it \
             from the host, so use an explicit `signed char` or `unsigned char` spelling"
                .to_string(),
        );
    }
    if base == "__fp16" {
        return ParseError(
            "`__fp16` has a target-dependent half format; use `_Float16` for \
             unambiguous IEEE binary16"
                .to_string(),
        );
    }
    ParseError(format!(
        "unmapped C type `{base}` at a boundary use site: it is neither a mapped \
         scalar/builtin nor a named type declared by this header. If another \
         ambient mirror declares it, add `/* @subscript-external {base} */` to \
         this header; refusing to emit an unresolved name otherwise."
    ))
}

/// True when `base` is plain `char`.
///
/// A `const char *` string view is byte-oriented and does not depend on
/// scalar signedness. Scalar mapping deliberately leaves `char` unmapped.
fn is_plain_char(base: &str) -> bool {
    base == "char"
}

/// Language spelling of a C scalar or raw builtin, or `None` for a named
/// type. The stdint typedefs and the width-stable raw builtins map to the
/// sized numerics (`specs/blocks/compiler.md` §13.2). Two deliberate
/// exclusions fail loud rather than mirror a target-dependent width:
///
/// - `long`/`unsigned long` — 64-bit on LP64 (Unix) but 32-bit on LLP64
///   (Windows); an ABI-stable header must spell a 64-bit int
///   `int64_t`/`long long`, so a bare `long` is unmapped.
/// - plain `char` — target-dependent signedness is never inferred from
///   the generator host.
/// - `__fp16` — ARM's alternative half format is not IEEE binary16;
///   `_Float16` is the unambiguous spelling.
///
/// `int`/`unsigned int` (32-bit on every supported target) and `long
/// long`/`unsigned long long` (64-bit everywhere) are width-stable and
/// mapped.
pub(super) fn lang_scalar(base: &str) -> Option<&'static str> {
    subscript_boundary::c_kind(base).map(|kind| kind.language)
}

mod constant;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod shared_graph_tests {
    use super::*;
    #[test]
    fn lowerable_cost() {
        crate::graph_test::measure(|p, r| {
            validate_lowerable_boundary_aggregate(p, r, "S0", "S0", &mut HashSet::new()).unwrap();
        });
    }
    #[test]
    fn owners_cost() {
        crate::graph_test::measure(|p, r| {
            collect_recursive_string_owners(
                p,
                r,
                "S0",
                &HashSet::new(),
                &mut HashSet::new(),
                &mut HashSet::new(),
            )
            .unwrap();
        });
    }
}

#[cfg(test)]
mod fixed_array_parameter_tests {
    #[test]
    fn fixed_array_records_const_and_accepts_a_string_view_fill() {
        let header = "#include <stdint.h>\n#include <stddef.h>\ntypedef struct View { const char *data; size_t len; } View;\ntypedef struct Item { View label; int32_t n; } Item;\nvoid fill(Item values[2]);\nvoid fillWithCount(Item values[2], size_t tag);\nint32_t read(const int32_t values[4]);\n";
        let mirror =
            crate::generate_for_header(header, "array.h").expect("array fill has a read lowering");
        assert!(mirror.contains("function=\"fill\" parameter=\"values\" const=false"));
        assert!(mirror.contains("function=\"read\" parameter=\"values\" const=true"));
        assert!(mirror.contains("FixedArray<Item, 2>"));
        assert!(mirror.contains("FixedArray<i32, 4>"));
    }

    #[test]
    fn mutable_array_elements_are_read_roots() {
        let header = "typedef struct Item { void *userdata; } Item;\nvoid fill(Item values[2]);\n";
        let mirror = crate::generate_for_header(header, "array.h")
            .expect("compiler.md §325 checks a changed userdata slot");
        assert!(mirror.contains("userdata: object | null"));
        let constant = header.replace("Item values[2]", "const Item values[2]");
        crate::generate_for_header(&constant, "array.h").expect("const array is an input");
    }
}

#[cfg(test)]
mod pointer_array_tests {
    fn reject_parameter(parameter: &str, member: &str) {
        let header = format!("#include <stdint.h>\ntypedef struct P {{ int32_t x; }} P;\nvoid consume({parameter});\n");
        let error = crate::generate_for_header(&header, "pointer-array.h")
            .expect_err("a pointer array has no mirror type");
        assert_eq!(error.0, format!("foreign function `consume` parameter `{member}`: an array of pointers has no mirror type"));
    }

    #[test]
    fn rejects_a_mutable_scalar_pointer_array_parameter() {
        reject_parameter("int32_t *v[4]", "v");
    }

    #[test]
    fn rejects_a_const_scalar_pointer_array_parameter() {
        reject_parameter("const int32_t *v[4]", "v");
    }

    #[test]
    fn rejects_a_struct_pointer_array_parameter() {
        reject_parameter("P *p[2]", "p");
    }

    #[test]
    fn rejects_a_const_byte_pointer_array_parameter() {
        reject_parameter("const unsigned char *n[4]", "n");
    }

    #[test]
    fn rejects_a_pointer_array_struct_field() {
        let error = crate::generate_for_header(
            "#include <stdint.h>\ntypedef struct Holder { int32_t *v[4]; } Holder;\n",
            "pointer-array.h",
        )
        .expect_err("a pointer array field has no mirror type");
        assert_eq!(
            error.0,
            "struct `Holder` field `v`: an array of pointers has no mirror type"
        );
    }
}
