//! Validates C boundary positions and aggregate lowering under compiler.md §28, §32, and §33.

use super::*;

/// Rejects every visible `_Nullable` position except a direct registered
/// opaque-handle field (§31.2), a boundary-struct pointer field (§33), or a
/// direct registered opaque-handle foreign-function parameter (§35). The
/// frontend records qualifiers at every nested type layer, so a pair element
/// or an outer pointer qualifier reaches this check too instead of being
/// erased.
pub(super) fn validate_nullable_positions(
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
pub(super) fn validate_pointer_arrays(parsed: &Parsed) -> Result<(), ParseError> {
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

pub(super) fn is_direct_registered_handle(
    field: &CField,
    registry: &HashMap<String, Kind>,
) -> bool {
    !field.pointer
        && field.array_len.is_none()
        && matches!(
            registry.get(&field.base),
            Some(Kind::Handle | Kind::External)
        )
}

/// Types that a foreign parameter or result reaches (compiler.md §326 rule 4).
pub(super) fn boundary_reachable_types(parsed: &Parsed) -> HashSet<&str> {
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
pub(super) fn validate_boundary_positions(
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
pub(super) fn validate_lowerable_boundary_aggregate(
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
pub(super) fn collect_recursive_string_owners(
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
