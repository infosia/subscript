//! Generator for the embedding host's C header.
//!
//! The declarations are read from the runtime's Rust `extern "C"`
//! definitions. Unsupported Rust types fail generation instead of
//! producing an ABI guess.

const HOST_OPERATION_SOURCE: &str = include_str!("context/host_operation.rs");

const FILE_SOURCE: &str = include_str!("ffi/files.rs");
const FFI_SOURCE: &str = include_str!("ffi.rs");
const TASK_SOURCE: &str = include_str!("context/async_inspection.rs");
const CONTEXT_SOURCE: &str = include_str!("context.rs");
const WORKER_SOURCE: &str = include_str!("worker.rs");
const COLLECTION_STATS_SOURCE: &str = include_str!("context/collection_stats.rs");

/// The fields of `subscript_rt_collection_stats`, in the sequence of
/// `compiler.md` §353 rule 2. Each field is `uint64_t`.
const COLLECTION_STATS_FIELDS: [&str; 15] = [
    "automatic_collections",
    "explicit_collections",
    "total_ns",
    "max_ns",
    "last_ns",
    "last_words_read",
    "max_words_read",
    "last_live_bytes_after",
    "mark_steps",
    "forced_ends",
    "max_pause_words_read",
    "sweep_steps",
    "max_pause_slots_swept",
    "late_sweeps",
    "pauses",
];

/// Context functions whose `ffi.rs` documentation the header carries: the
/// bracket of the outermost exit, the explicit collection, the memory
/// metrics, the statistics of the collections, and the mark in steps
/// (`compiler.md` §342 rules 8a, 13, and 20, §353 rule 3, and §356 rules 16
/// and 18).
const DOCUMENTED_CONTEXT_FUNCTIONS: [&str; 9] = [
    "subscript_rt_ctx_enter_script",
    "subscript_rt_ctx_exit_script",
    "subscript_rt_ctx_collect",
    "subscript_rt_ctx_live_allocations",
    "subscript_rt_ctx_live_bytes",
    "subscript_rt_ctx_collection_stats",
    "subscript_rt_ctx_reset_collection_stats",
    "subscript_rt_ctx_set_collection_step",
    "subscript_rt_ctx_collect_step",
];

#[derive(Debug)]
struct Function {
    name: String,
    params: Vec<(String, String)>,
    result: String,
}

/// Renders the generated host C header from the runtime's Rust
/// declarations.
///
/// # Errors
///
/// Returns an error when a host function or callback declaration cannot
/// be parsed or contains a Rust type with no explicit C spelling.
pub fn render() -> Result<String, String> {
    let observer_docs = docs_for(CONTEXT_SOURCE, "pub type TrapObserver")?;
    let observer = parse_fn_type(CONTEXT_SOURCE, "TrapObserver")?;
    let print_observer_docs = docs_for(CONTEXT_SOURCE, "pub type PrintObserver")?;
    let print_observer = parse_fn_type(CONTEXT_SOURCE, "PrintObserver")?;
    let diagnostics_observer_docs = docs_for(CONTEXT_SOURCE, "pub type DiagnosticsObserver")?;
    let diagnostics_observer = parse_fn_type(CONTEXT_SOURCE, "DiagnosticsObserver")?;
    let allocation_visitor_docs = docs_for(CONTEXT_SOURCE, "pub type AllocationVisitor")?;
    let allocation_visitor = parse_fn_type(CONTEXT_SOURCE, "AllocationVisitor")?;
    let entry_docs = docs_for(CONTEXT_SOURCE, "pub type ScriptMainEntry")?;
    let entry = parse_fn_type(CONTEXT_SOURCE, "ScriptMainEntry")?;
    let worker_init_docs = docs_for(WORKER_SOURCE, "pub type WorkerInit")?;
    let worker_init = parse_fn_type(WORKER_SOURCE, "WorkerInit")?;
    let worker_entry_docs = docs_for(WORKER_SOURCE, "pub type WorkerEntry")?;
    let worker_entry = parse_fn_type(WORKER_SOURCE, "WorkerEntry")?;
    let freed_handle_diagnostics_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_set_freed_handle_diagnostics",
    )?;
    let collection_setter_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_set_collection",
    )?;
    let print_observer_setter_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_set_print_observer",
    )?;
    let diagnostics_observer_setter_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_set_diagnostics_observer",
    )?;
    let binding_count_advisory_setter_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_set_binding_count_advisory",
    )?;
    let callback_release_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_callback_release",
    )?;
    let async_pending_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_async_pending",
    )?;
    let async_step_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_async_step",
    )?;
    let async_step_budget_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_async_step_budget",
    )?;
    let async_unfinished_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_async_unfinished",
    )?;
    let async_wait_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_async_wait",
    )?;
    let task_visitor_docs = docs_for(TASK_SOURCE, "pub type AsyncTaskVisitor")?;
    let task_visitor = parse_fn_type(TASK_SOURCE, "AsyncTaskVisitor")?;
    let task_visit_docs = docs_for(
        FFI_SOURCE,
        "pub unsafe extern \"C\" fn subscript_rt_ctx_visit_async_tasks",
    )?;
    let mut functions = parse_functions(FFI_SOURCE, "subscript_rt_ctx_")?;
    functions.extend(parse_functions(FFI_SOURCE, "subscript_rt_complete_")?);
    functions.extend(parse_functions(FILE_SOURCE, "subscript_rt_ctx_")?);
    functions.sort_by(|a, b| a.name.cmp(&b.name));
    // §111 rule 5a. The registration reader is host API, and its name
    // carries no `subscript_rt_ctx_` prefix, so the generator names it.
    // The other `subscript_rt_cb_` entries are generated-code API and
    // stay out of this header.
    let mut registration_functions =
        parse_functions(FFI_SOURCE, "subscript_rt_cb_registration_context")?;
    registration_functions.sort_by(|a, b| a.name.cmp(&b.name));
    let mut worker_functions = parse_functions(FFI_SOURCE, "subscript_rt_worker_")?;
    worker_functions.sort_by(|a, b| a.name.cmp(&b.name));

    let mut out = String::new();
    out.push_str(
        "/* DO NOT EDIT. Generated by `cargo run --offline -p subscript-runtime \
         --bin generate-host-header`.\n",
    );
    out.push_str(
        " * Source of truth: runtime/src/ffi.rs, runtime/src/context.rs, and runtime/src/worker.rs.\n",
    );
    out.push_str(" */\n");
    out.push_str("#ifndef SUBSCRIPT_RUNTIME_H\n");
    out.push_str("#define SUBSCRIPT_RUNTIME_H\n\n");
    out.push_str("#include <stdint.h>\n#include <stddef.h>\n\n");
    out.push_str("/* Recommended freed-handle diagnostics retention budget. The runtime does\n");
    out.push_str(" * not treat this value specially. */\n");
    out.push_str(&format!(
        "#define SUBSCRIPT_RT_FREED_HANDLE_DIAGNOSTICS_DEFAULT_MAX_RETAINED_BYTES \
         UINT64_C({})\n\n",
        crate::FREED_HANDLE_DIAGNOSTICS_DEFAULT_MAX_RETAINED_BYTES
    ));
    out.push_str("/* Diagnostics advisory kinds. */\n");
    out.push_str(&format!(
        "#define SUBSCRIPT_RT_DIAGNOSTICS_ADVISORY_CALLBACK_USERDATA_FREE UINT32_C({})\n",
        crate::DIAGNOSTICS_ADVISORY_CALLBACK_USERDATA_FREE
    ));
    out.push_str(&format!(
        "#define SUBSCRIPT_RT_DIAGNOSTICS_ADVISORY_BINDING_COUNT UINT32_C({})\n\n",
        crate::DIAGNOSTICS_ADVISORY_BINDING_COUNT
    ));
    out.push_str("#ifdef __cplusplus\n");
    out.push_str("extern \"C\" {\n");
    out.push_str("#endif\n\n");
    out.push_str("typedef struct subscript_rt_context subscript_rt_context;\n\n");
    out.push_str("typedef struct subscript_rt_worker subscript_rt_worker;\n");
    out.push_str("typedef struct subscript_rt_worker_inbox subscript_rt_worker_inbox;\n");
    out.push_str("typedef struct subscript_rt_worker_outbox subscript_rt_worker_outbox;\n\n");
    out.push_str("typedef struct subscript_rt_worker_message_descriptor {\n");
    out.push_str("    uint64_t payload_size;\n");
    out.push_str("    uint64_t string_slot_count;\n");
    out.push_str("    const uint64_t* string_slot_offsets;\n");
    out.push_str("} subscript_rt_worker_message_descriptor;\n\n");
    out.push_str(&format!(
        "/* Null conversion trap kinds (compiler.md §124). */\n#define SUBSCRIPT_RT_TRAP_NULL_NARROWING {}u\n#define SUBSCRIPT_RT_TRAP_SHARED_NULL_NARROWING {}u\n\n",
        crate::TrapKind::NullNarrowing as u32,
        crate::TrapKind::SharedNullNarrowing as u32,
    ));
    out.push_str(&format!("/* Generator value trap (compiler.md §145). */\n#define SUBSCRIPT_RT_TRAP_GENERATOR_DONE_VALUE {}u\n\n", crate::TrapKind::GeneratorDoneValue as u32));
    out.push_str(&format!(
        "/* Task group trap (compiler.md §170). */\n#define SUBSCRIPT_RT_TRAP_TASK_GROUP {}u\n\n",
        crate::TrapKind::TaskGroup as u32
    ));
    out.push_str(&format!(
        "/* Host entry reentry trap (compiler.md §223). */\n#define SUBSCRIPT_RT_TRAP_HOST_ENTRY_REENTRY {}u\n\n",
        crate::TrapKind::HostEntryReentry as u32
    ));
    out.push_str(&format!(
        "/* Worker Context spawn trap (compiler.md section 275). */\n#define SUBSCRIPT_RT_TRAP_WORKER_SPAWN_IN_WORKER {}u\n\n",
        crate::TrapKind::WorkerSpawnInWorker as u32
    ));
    push_comment(&mut out, &observer_docs);
    out.push_str("typedef ");
    out.push_str(&c_fn_pointer("subscript_rt_trap_observer", &observer)?);
    out.push_str(";\n\n");
    push_comment(&mut out, &print_observer_docs);
    out.push_str("typedef ");
    out.push_str(&c_fn_pointer(
        "subscript_rt_print_observer",
        &print_observer,
    )?);
    out.push_str(";\n\n");
    push_comment(&mut out, &diagnostics_observer_docs);
    out.push_str("typedef ");
    out.push_str(&c_fn_pointer(
        "subscript_rt_diagnostics_observer",
        &diagnostics_observer,
    )?);
    out.push_str(";\n\n");
    push_comment(&mut out, &allocation_visitor_docs);
    out.push_str("typedef ");
    out.push_str(&c_fn_pointer(
        "subscript_rt_alloc_visitor",
        &allocation_visitor,
    )?);
    out.push_str(";\n\n");
    push_comment_with_c_docs(
        &mut out,
        &entry_docs,
        &[
            "",
            "compiler.md §142 rules 1 and 2:",
            "A handle value from the host transfers no ownership, by any route:",
            "an entry parameter, a foreign-call result, or a field or element of",
            "a value that the host fills.",
            "The script can copy the handle, keep it, and use it in a later call.",
            "The host keeps the object valid while any script code of that Context",
            "can use the handle.",
            "A script object that holds the handle keeps nothing alive on the host side.",
            "The language and runtime do not detect use after the host destroys the object.",
        ],
    );
    out.push_str("typedef ");
    out.push_str(&c_fn_pointer("subscript_main_entry", &entry)?);
    out.push_str(";\n\n");
    push_comment(&mut out, &worker_init_docs);
    out.push_str("typedef ");
    out.push_str(&c_fn_pointer("subscript_rt_worker_init", &worker_init)?);
    out.push_str(";\n\n");
    push_comment(&mut out, &worker_entry_docs);
    out.push_str("typedef ");
    out.push_str(&c_fn_pointer("subscript_rt_worker_entry", &worker_entry)?);
    out.push_str(";\n\n");
    out.push_str("/* The program header declares the entry module's checked host API. */\n");
    out.push_str(&c_function("subscript_init", &entry)?);
    out.push_str(";\n\n");

    push_comment(
        &mut out,
        &docs_for(HOST_OPERATION_SOURCE, "pub struct CompletionEndpoint")?,
    );
    out.push_str("typedef struct subscript_rt_completion {\n");
    for field in ["context_id", "operation_id"] {
        push_comment(
            &mut out,
            &docs_for(HOST_OPERATION_SOURCE, &format!("pub {field}:"))?,
        );
        out.push_str(&format!("    uint64_t {field};\n"));
    }
    out.push_str("} subscript_rt_completion;\n\n");
    push_comment(
        &mut out,
        &docs_for(HOST_OPERATION_SOURCE, "pub enum CompletionStatus")?,
    );
    out.push_str("typedef enum subscript_rt_completion_status {\n");
    use crate::context::CompletionStatus;
    for (rust, c, value) in [
        ("Ok", "OK", CompletionStatus::Ok),
        ("Stale", "STALE", CompletionStatus::Stale),
        ("Duplicate", "DUPLICATE", CompletionStatus::Duplicate),
        ("Mismatch", "MISMATCH", CompletionStatus::Mismatch),
        ("Trapped", "TRAPPED", CompletionStatus::Trapped),
        ("InvalidUtf8", "INVALID_UTF8", CompletionStatus::InvalidUtf8),
        ("TooLarge", "TOO_LARGE", CompletionStatus::TooLarge),
    ] {
        push_comment(
            &mut out,
            &docs_for(HOST_OPERATION_SOURCE, &format!("{rust} ="))?,
        );
        out.push_str(&format!(
            "    SUBSCRIPT_RT_COMPLETION_{c} = {},\n",
            value as u32
        ));
    }
    out.push_str("} subscript_rt_completion_status;\n\n");
    for (rust, c) in [
        ("FileReadCallback", "subscript_rt_file_read"),
        ("FileWriteCallback", "subscript_rt_file_write"),
    ] {
        let f = parse_fn_type(FILE_SOURCE, rust)?;
        let params = f
            .params
            .iter()
            .map(|(_, ty)| c_type(ty).map(str::to_owned))
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        push_comment(
            &mut out,
            &docs_for(FILE_SOURCE, &format!("pub type {rust}"))?,
        );
        out.push_str(&format!("typedef void (*{c})({params});\n"));
    }
    push_comment(&mut out, &docs_for(FILE_SOURCE, "pub struct FileProvider")?);
    out.push_str("typedef struct subscript_rt_file_provider {\n");
    for (field, c) in [
        ("size", "size_t"),
        ("userdata", "void*"),
        ("read", "subscript_rt_file_read"),
        ("write", "subscript_rt_file_write"),
    ] {
        out.push_str("    /**\n");
        for line in docs_for(FILE_SOURCE, &format!("pub {field}:"))? {
            out.push_str(&format!("     * {line}\n"));
        }
        out.push_str(&format!("     */\n    {c} {field};\n"));
    }
    out.push_str("} subscript_rt_file_provider;\n\n");

    out.push_str("typedef struct subscript_rt_async_step_report {\n");
    for field in ["dispatched", "pending", "unfinished", "budget_exhausted"] {
        out.push_str(&format!("    uint64_t {field};\n"));
    }
    out.push_str("} subscript_rt_async_step_report;\n\n");

    push_comment(
        &mut out,
        &docs_for(COLLECTION_STATS_SOURCE, "pub struct CollectionStats")?,
    );
    out.push_str("typedef struct subscript_rt_collection_stats {\n");
    for field in COLLECTION_STATS_FIELDS {
        out.push_str("    /**\n");
        for line in docs_for(COLLECTION_STATS_SOURCE, &format!("pub {field}:"))? {
            out.push_str(&format!("     * {line}\n"));
        }
        out.push_str(&format!("     */\n    uint64_t {field};\n"));
    }
    out.push_str("} subscript_rt_collection_stats;\n\n");

    out.push_str("/* Registered task record (compiler.md §169). */\n");
    out.push_str("typedef struct subscript_rt_async_task_info {\n");
    for field in ["task_id", "awaited_task_id"] {
        out.push_str(&format!("    uint64_t {field};\n"));
    }
    for field in [
        "state",
        "kind",
        "function_pos_id",
        "await_pos_id",
        "create_pos_id",
        "reserved",
    ] {
        out.push_str(&format!("    uint32_t {field};\n"));
    }
    out.push_str("} subscript_rt_async_task_info;\n\n");
    push_comment(&mut out, &task_visitor_docs);
    out.push_str("typedef ");
    out.push_str(&c_fn_pointer(
        "subscript_rt_async_task_visitor",
        &task_visitor,
    )?);
    out.push_str(";\n\n");

    for function in &functions {
        if function.name.starts_with("subscript_rt_complete_") {
            let declaration = format!("pub unsafe extern \"C\" fn {}", function.name);
            push_comment(&mut out, &docs_for(FFI_SOURCE, &declaration)?);
        }
        if DOCUMENTED_CONTEXT_FUNCTIONS.contains(&function.name.as_str()) {
            let declaration = format!("pub unsafe extern \"C\" fn {}", function.name);
            push_comment(&mut out, &docs_for(FFI_SOURCE, &declaration)?);
        }
        if function.name == "subscript_rt_ctx_visit_async_tasks" {
            push_comment(&mut out, &task_visit_docs);
        }
        if function.name == "subscript_rt_ctx_set_freed_handle_diagnostics" {
            push_comment(&mut out, &freed_handle_diagnostics_docs);
        }
        if function.name == "subscript_rt_ctx_set_collection" {
            push_comment(&mut out, &collection_setter_docs);
        }
        if function.name == "subscript_rt_ctx_set_print_observer" {
            push_comment(&mut out, &print_observer_setter_docs);
        }
        if function.name == "subscript_rt_ctx_set_file_provider" {
            let declaration = format!("pub unsafe extern \"C\" fn {}", function.name);
            push_comment(&mut out, &docs_for(FILE_SOURCE, &declaration)?);
        }
        if function.name == "subscript_rt_ctx_set_diagnostics_observer" {
            push_comment(&mut out, &diagnostics_observer_setter_docs);
        }
        if function.name == "subscript_rt_ctx_set_binding_count_advisory" {
            push_comment(&mut out, &binding_count_advisory_setter_docs);
        }
        if function.name == "subscript_rt_ctx_callback_release" {
            push_comment(&mut out, &callback_release_docs);
        }
        if function.name == "subscript_rt_ctx_async_pending" {
            push_comment(&mut out, &async_pending_docs);
        }
        if function.name == "subscript_rt_ctx_async_step" {
            push_comment(&mut out, &async_step_docs);
        }
        if function.name == "subscript_rt_ctx_async_step_budget" {
            push_comment(&mut out, &async_step_budget_docs);
        }
        if function.name == "subscript_rt_ctx_async_unfinished" {
            push_comment(&mut out, &async_unfinished_docs);
        }
        if function.name == "subscript_rt_ctx_async_wait" {
            push_comment(&mut out, &async_wait_docs);
        }
        out.push_str(&c_function(&function.name, function)?);
        out.push_str(";\n");
    }
    out.push('\n');
    for function in &registration_functions {
        let declaration = format!("pub unsafe extern \"C\" fn {}", function.name);
        let docs = docs_for(FFI_SOURCE, &declaration)?;
        push_comment(&mut out, &docs);
        out.push_str(&c_function(&function.name, function)?);
        out.push_str(";\n");
    }
    out.push('\n');
    for function in &worker_functions {
        let declaration = format!("pub unsafe extern \"C\" fn {}", function.name);
        let docs = docs_for(FFI_SOURCE, &declaration)?;
        push_comment(&mut out, &docs);
        out.push_str(&c_function(&function.name, function)?);
        out.push_str(";\n");
    }
    out.push_str("\n#ifdef __cplusplus\n");
    out.push_str("} /* extern \"C\" */\n");
    out.push_str("#endif\n\n");
    out.push_str("#endif /* SUBSCRIPT_RUNTIME_H */\n");
    Ok(out)
}

fn docs_for(source: &str, declaration: &str) -> Result<Vec<String>, String> {
    let lines: Vec<&str> = source.lines().collect();
    let index = lines
        .iter()
        .position(|line| line.trim_start().starts_with(declaration))
        .ok_or_else(|| format!("host header: missing Rust declaration `{declaration}`"))?;
    let mut docs = Vec::new();
    for line in lines[..index].iter().rev() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[") {
            continue;
        }
        let Some(doc) = trimmed.strip_prefix("///") else {
            break;
        };
        docs.push(doc.strip_prefix(' ').unwrap_or(doc).to_string());
    }
    docs.reverse();
    if docs.is_empty() {
        return Err(format!(
            "host header: Rust declaration `{declaration}` has no documentation"
        ));
    }
    Ok(docs)
}

fn push_comment(out: &mut String, docs: &[String]) {
    push_comment_with_c_docs(out, docs, &[]);
}

fn push_comment_with_c_docs(out: &mut String, docs: &[String], c_docs: &[&str]) {
    out.push_str("/**\n");
    for line in docs
        .iter()
        .map(|line| rewrite_context_c_type(line))
        .chain(c_docs.iter().map(|line| (*line).to_owned()))
    {
        out.push_str(" *");
        if !line.is_empty() {
            out.push(' ');
            out.push_str(&line);
        }
        out.push('\n');
    }
    out.push_str(" */\n");
}

fn rewrite_context_c_type(text: &str) -> String {
    const FROM: &str = "Context";
    const TO: &str = "subscript_rt_context";

    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    for (start, _) in text.match_indices(FROM) {
        let end = start + FROM.len();
        let left_is_identifier =
            start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
        let right_is_identifier =
            end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
        if left_is_identifier || right_is_identifier {
            continue;
        }
        out.push_str(&text[cursor..start]);
        out.push_str(TO);
        cursor = end;
    }
    out.push_str(&text[cursor..]);
    out
}

fn parse_fn_type(source: &str, name: &str) -> Result<Function, String> {
    let marker = format!("pub type {name}");
    let start = source
        .find(&marker)
        .ok_or_else(|| format!("host header: missing Rust type `{name}`"))?;
    let tail = &source[start..];
    let end = tail
        .find(';')
        .ok_or_else(|| format!("host header: unterminated Rust type `{name}`"))?;
    let declaration = &tail[..end];
    let signature = declaration
        .split_once('=')
        .map(|(_, signature)| signature)
        .ok_or_else(|| format!("host header: malformed Rust type `{name}`"))?;
    parse_signature(name, signature)
}

fn parse_functions(source: &str, prefix: &str) -> Result<Vec<Function>, String> {
    let lines: Vec<&str> = source.lines().collect();
    let mut functions = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        if !line.contains("extern \"C\" fn") || !line.contains(prefix) {
            index += 1;
            continue;
        }
        let mut declaration = line.trim().to_string();
        while !declaration.contains('{') {
            index += 1;
            let next = lines.get(index).ok_or_else(|| {
                format!("host header: unterminated Rust function near `{declaration}`")
            })?;
            declaration.push(' ');
            declaration.push_str(next.trim());
        }
        let signature = declaration
            .split_once("fn ")
            .map(|(_, signature)| signature)
            .ok_or_else(|| format!("host header: malformed Rust function `{declaration}`"))?;
        let function = parse_signature("", signature)?;
        if function.name.starts_with(prefix) {
            functions.push(function);
        }
        index += 1;
    }
    if functions.is_empty() {
        return Err(format!(
            "host header: no Rust functions with prefix `{prefix}`"
        ));
    }
    Ok(functions)
}

fn parse_signature(fallback_name: &str, signature: &str) -> Result<Function, String> {
    let signature = signature.trim();
    let open = signature
        .find('(')
        .ok_or_else(|| format!("host header: function has no parameter list `{signature}`"))?;
    let name = signature[..open]
        .split_whitespace()
        .last()
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback_name)
        .to_string();
    let mut depth = 0usize;
    let mut close = None;
    for (offset, ch) in signature[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close = Some(open + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close.ok_or_else(|| {
        format!("host header: function has an unterminated parameter list `{signature}`")
    })?;
    let mut params = Vec::new();
    for param in signature[open + 1..close].split(',') {
        let param = param.trim();
        if param.is_empty() {
            continue;
        }
        let (name, ty) = param
            .split_once(':')
            .ok_or_else(|| format!("host header: unnamed Rust parameter `{param}`"))?;
        params.push((name.trim().to_string(), normalize_type(ty)));
    }
    let tail = signature[close + 1..]
        .split('{')
        .next()
        .unwrap_or_default()
        .trim();
    let result = tail
        .strip_prefix("->")
        .map_or_else(|| "()".to_string(), normalize_type);
    Ok(Function {
        name,
        params,
        result,
    })
}

fn normalize_type(ty: &str) -> String {
    ty.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn c_type(rust: &str) -> Result<&'static str, String> {
    match rust {
        "()" => Ok("void"),
        "usize" => Ok("size_t"),
        "*const FileProvider" => Ok("const subscript_rt_file_provider*"),
        "CompletionEndpoint" => Ok("subscript_rt_completion"),
        "CompletionStatus" => Ok("subscript_rt_completion_status"),
        "*const c_void" => Ok("const void*"),
        "*const std::ffi::c_char" => Ok("const char*"),
        "i32" => Ok("int32_t"),
        "i64" => Ok("int64_t"),
        "u32" => Ok("uint32_t"),
        "u64" => Ok("uint64_t"),
        "*const AsyncTaskInfo" => Ok("const subscript_rt_async_task_info*"),
        "Option<AsyncTaskVisitor>" => Ok("subscript_rt_async_task_visitor"),
        "AsyncStepReport" => Ok("subscript_rt_async_step_report"),
        "*mut CollectionStats" => Ok("subscript_rt_collection_stats*"),
        "*mut Context" => Ok("subscript_rt_context*"),
        "*const Context" => Ok("const subscript_rt_context*"),
        "*mut Worker" => Ok("subscript_rt_worker*"),
        "*mut WorkerInbox" => Ok("subscript_rt_worker_inbox*"),
        "*mut WorkerOutbox" => Ok("subscript_rt_worker_outbox*"),
        "*const crate::worker::WorkerMessageDescriptor" => {
            Ok("const subscript_rt_worker_message_descriptor*")
        }
        "*mut u8" => Ok("uint8_t*"),
        "*mut u64" => Ok("uint64_t*"),
        "*const u8" => Ok("const uint8_t*"),
        "*mut c_void" | "*mut std::ffi::c_void" => Ok("void*"),
        "Option<TrapObserver>" => Ok("subscript_rt_trap_observer"),
        "Option<PrintObserver>" => Ok("subscript_rt_print_observer"),
        "Option<DiagnosticsObserver>" => Ok("subscript_rt_diagnostics_observer"),
        "Option<AllocationVisitor>" => Ok("subscript_rt_alloc_visitor"),
        "Option<WorkerInit>" => Ok("subscript_rt_worker_init"),
        "Option<WorkerEntry>" => Ok("subscript_rt_worker_entry"),
        other => Err(format!(
            "host header: Rust type `{other}` has no explicit C spelling"
        )),
    }
}

fn c_params(function: &Function) -> Result<String, String> {
    if function.params.is_empty() {
        return Ok("void".to_string());
    }
    function
        .params
        .iter()
        .map(|(name, ty)| Ok(format!("{} {name}", c_type(ty)?)))
        .collect::<Result<Vec<_>, String>>()
        .map(|params| params.join(", "))
}

fn c_function(name: &str, function: &Function) -> Result<String, String> {
    Ok(format!(
        "{} {name}({})",
        c_type(&function.result)?,
        c_params(function)?
    ))
}

fn c_fn_pointer(name: &str, function: &Function) -> Result<String, String> {
    Ok(format!(
        "{} (*{name})({})",
        c_type(&function.result)?,
        c_params(function)?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::WorkerMessageDescriptor;

    #[test]
    fn generated_host_header_is_byte_identical() {
        let committed = include_str!("../include/subscript_runtime.h");
        assert_eq!(
            render().expect("render host header").as_bytes(),
            committed.as_bytes(),
            "the committed host header drifted; regenerate with \
             `cargo run --offline -p subscript-runtime --bin generate-host-header`"
        );
    }

    #[test]
    fn generated_host_header_documents_host_handle_lifetime() {
        let header = render().expect("render host header");
        assert_eq!(header.matches("compiler.md §142 rules 1 and 2:").count(), 1);
        assert!(header.contains(
            r#"/**
 * C calling convention shared by the module initializer (`subscript_init`) and every
 * supported host export.
 *
 * The host brackets each call with `subscript_rt_ctx_enter_script` and
 * `subscript_rt_ctx_exit_script` (compiler.md §342 rule 8a). A call does not
 * mark the outermost exit by itself. The exit that takes the script depth to
 * zero runs the collection that an allocation requested, and reports a failed
 * task that nobody awaits as an `UncaughtException` trap at the throw position,
 * on the detection schedule (rules 8, 14, and 15). Without the bracket, an
 * export with no loop and no call does not reclaim its memory across calls,
 * and no outermost exit reports such a failure. The bracket also lets the
 * host clear a trap.
 *
 * An ordinary run entry uses `subscript_export_main`; a host-owned entry may instead
 * drive other zero-argument `void` exports using the symbol
 * `subscript_export_<name>` and this same C signature.
 *
 * compiler.md §223: a host entry is `subscript_init`, each
 * `subscript_export_<name>`, `subscript_rt_ctx_async_step`, and
 * `subscript_rt_ctx_async_step_budget`. A call of a host entry while a host
 * entry of the same subscript_rt_context runs, from a foreign function or from a callback
 * that C calls, runs no script code. It sets the trap kind
 * `SUBSCRIPT_RT_TRAP_HOST_ENTRY_REENTRY`, and the outer entry stops with that
 * trap when the foreign call returns.
 *
 * compiler.md §224: a stored callback that the host calls outside a host
 * entry is a host entry for its run. No outer entry exists, so its trap stays
 * on the subscript_rt_context for the host to read with `subscript_rt_ctx_trap_kind`.
 *
 * compiler.md §142 rules 1 and 2:
 * A handle value from the host transfers no ownership, by any route:
 * an entry parameter, a foreign-call result, or a field or element of
 * a value that the host fills.
 * The script can copy the handle, keep it, and use it in a later call.
 * The host keeps the object valid while any script code of that Context
 * can use the handle.
 * A script object that holds the handle keeps nothing alive on the host side.
 * The language and runtime do not detect use after the host destroys the object.
 */
typedef void (*subscript_main_entry)(subscript_rt_context* ctx);
"#
        ));
    }

    #[test]
    fn generated_host_header_states_the_collection_rules_for_the_host() {
        let header = render().expect("render host header");
        let lines: Vec<&str> = header.lines().collect();
        for name in DOCUMENTED_CONTEXT_FUNCTIONS {
            // A declaration is a line outside a comment; a comment can quote
            // a call.
            let index = lines
                .iter()
                .position(|line| !line.starts_with(" *") && line.contains(&format!(" {name}(")))
                .unwrap_or_else(|| panic!("{name} is declared"));
            assert_eq!(lines[index - 1], " */", "{name} carries its documentation");
        }
        // Control: an undocumented declaration has no comment before it.
        let index = lines
            .iter()
            .position(|line| line.contains(" subscript_rt_ctx_reserved_bytes("))
            .expect("reserved bytes is declared");
        assert_ne!(lines[index - 1], " */");
        assert_eq!(header.matches("§342 rule 19").count(), 3);
        assert_eq!(header.matches("§342 rule 20").count(), 2);
    }

    #[test]
    fn generated_host_header_names_the_generator_value_trap() {
        let header = render().expect("render host header");
        assert!(header.contains("#define SUBSCRIPT_RT_TRAP_GENERATOR_DONE_VALUE 32u"));
        assert!(header.contains("#define SUBSCRIPT_RT_TRAP_HOST_ENTRY_REENTRY 34u"));
        assert!(header.contains("#define SUBSCRIPT_RT_TRAP_WORKER_SPAWN_IN_WORKER 35u"));
    }

    #[test]
    fn generated_host_header_distinguishes_null_conversion_kinds() {
        let header = render().expect("render host header");
        assert!(header.contains("#define SUBSCRIPT_RT_TRAP_NULL_NARROWING 4u"));
        assert!(header.contains("#define SUBSCRIPT_RT_TRAP_SHARED_NULL_NARROWING 31u"));
    }

    #[test]
    fn generated_host_header_carries_the_observer_aliasing_rule() {
        let header = render().expect("render host header");
        assert!(header
            .contains("calling any `subscript_rt_*` API that takes that subscript_rt_context"));
        assert!(header.contains("pointer smuggled in `userdata`"));
        assert!(header.contains("undefined behaviour"));
    }

    #[test]
    fn generated_host_header_documents_the_async_checkpoint() {
        let header = render().expect("render host header");
        assert!(header.contains("subscript_rt_ctx_async_pending"));
        assert!(header.contains("subscript_rt_ctx_async_step"));
        assert!(header.contains("subscript_rt_ctx_async_unfinished"));
        assert!(
            header.contains("subscript_rt_async_step_report subscript_rt_ctx_async_step_budget(")
        );
        assert!(header.contains("compiler.md` §168"));
        assert!(header.contains("This API is no time limit."));
        assert!(header.contains("Work remains while `pending` is not zero."));
        // The three observers of `compiler.md` §94.2: what a checkpoint can
        // advance, what one checkpoint does, and what stays unfinished.
        assert!(header.contains("runnable continuations"));
        assert!(header.contains("drains the ready queue to\n * empty"));
        assert!(header.contains("started invocations without a completion"));
        assert!(header.contains("On a trapped subscript_rt_context this\n * is a no-op"));
    }

    /// `compiler.md` §349.2 item 6: the wait function and the kind number.
    #[test]
    fn generated_host_header_declares_the_worker_receive_wait() {
        let header = render().expect("render host header");
        let lines: Vec<&str> = header.lines().collect();
        for name in ["subscript_rt_ctx_async_wait", "subscript_rt_worker_receive"] {
            let index = lines
                .iter()
                .position(|line| line.contains(&format!(" {name}(")))
                .unwrap_or_else(|| panic!("{name} is declared"));
            assert_eq!(lines[index - 1], " */", "{name} carries its documentation");
        }
        assert!(header
            .contains("int32_t subscript_rt_ctx_async_wait(const subscript_rt_context* ctx);"));
        assert!(header.contains(
            "uint8_t* subscript_rt_worker_receive(subscript_rt_context* parent, \
             subscript_rt_worker* worker, uint32_t pos_id);"
        ));
        assert!(header.contains("Only a driver that owns its loop calls it"));
        assert!(header.contains("worker receive=5"));
        assert!(header.contains(
            "since the last step that read the\n * outboxes (`compiler.md` §349 rule 10)"
        ));
    }

    #[test]
    fn generated_host_header_exposes_and_documents_workers() {
        let header = render().expect("render host header");
        assert!(header.contains("typedef struct subscript_rt_worker subscript_rt_worker;"));
        assert!(header.contains("typedef void (*subscript_rt_worker_entry)("));
        assert!(header.contains("subscript_rt_worker_spawn"));
        assert!(header.contains("subscript_rt_worker_inbox_wait"));
        assert!(header.contains("condition variable and never spins"));
        assert!(header.contains("trap kind 22 (`worker-trapped`)"));
    }

    #[test]
    fn generated_worker_message_descriptor_matches_the_rust_c_layout() {
        let header = render().expect("render host header");
        let descriptor = concat!(
            "typedef struct subscript_rt_worker_message_descriptor {\n",
            "    uint64_t payload_size;\n",
            "    uint64_t string_slot_count;\n",
            "    const uint64_t* string_slot_offsets;\n",
            "} subscript_rt_worker_message_descriptor;"
        );
        assert!(header.contains(descriptor));
        assert_eq!(
            std::mem::offset_of!(WorkerMessageDescriptor, payload_size),
            0
        );
        assert_eq!(
            std::mem::offset_of!(WorkerMessageDescriptor, string_slot_count),
            8
        );
        assert_eq!(
            std::mem::offset_of!(WorkerMessageDescriptor, string_slot_offsets),
            16
        );
        assert_eq!(std::mem::size_of::<WorkerMessageDescriptor>(), 24);
    }

    /// `compiler.md` §353 acceptance 6: the header declares the record and
    /// the two functions, and the layout of the record is the layout of the
    /// Rust record (invariant 1).
    // compiler.md §417 rule 4: verify each offset.
    // Cost: zero heap objects in a Context; no build. The test renders header text.
    #[test]
    fn generated_collection_stats_match_the_rust_c_layout() {
        use crate::context::CollectionStats;
        let header = render().expect("render host header");
        let start = header
            .find("typedef struct subscript_rt_collection_stats {\n")
            .expect("the record is declared");
        let end = start
            + header[start..]
                .find("} subscript_rt_collection_stats;")
                .expect("the record ends");
        let body = &header[start..end];
        let declared: Vec<&str> = body
            .lines()
            .filter_map(|line| line.trim().strip_suffix(';'))
            .collect();
        let expected: Vec<String> = COLLECTION_STATS_FIELDS
            .iter()
            .map(|field| format!("uint64_t {field}"))
            .collect();
        assert_eq!(declared, expected);
        let offsets = [
            core::mem::offset_of!(CollectionStats, automatic_collections),
            core::mem::offset_of!(CollectionStats, explicit_collections),
            core::mem::offset_of!(CollectionStats, total_ns),
            core::mem::offset_of!(CollectionStats, max_ns),
            core::mem::offset_of!(CollectionStats, last_ns),
            core::mem::offset_of!(CollectionStats, last_words_read),
            core::mem::offset_of!(CollectionStats, max_words_read),
            core::mem::offset_of!(CollectionStats, last_live_bytes_after),
            core::mem::offset_of!(CollectionStats, mark_steps),
            core::mem::offset_of!(CollectionStats, forced_ends),
            core::mem::offset_of!(CollectionStats, max_pause_words_read),
            core::mem::offset_of!(CollectionStats, sweep_steps),
            core::mem::offset_of!(CollectionStats, max_pause_slots_swept),
            core::mem::offset_of!(CollectionStats, late_sweeps),
            core::mem::offset_of!(CollectionStats, pauses),
        ];
        // The C offset of field `index` of a struct of `uint64_t` fields
        // with no padding is `8 * index`.
        for (index, offset) in offsets.into_iter().enumerate() {
            assert_eq!(offset, 8 * index, "{}", COLLECTION_STATS_FIELDS[index]);
        }
        assert_eq!(core::mem::size_of::<CollectionStats>(), 8 * declared.len());
        assert!(header.contains(
            "void subscript_rt_ctx_collection_stats(const subscript_rt_context* ctx, \
             subscript_rt_collection_stats* out);"
        ));
        assert!(header
            .contains("void subscript_rt_ctx_reset_collection_stats(subscript_rt_context* ctx);"));
        // compiler.md §356 acceptance 6 and §357 acceptance 7: the record
        // has 15 fields, and the header declares the two functions of the
        // mark in steps.
        assert_eq!(core::mem::size_of::<CollectionStats>(), 120);
        assert!(header.contains(
            "int32_t subscript_rt_ctx_set_collection_step(subscript_rt_context* ctx, \
             uint64_t budget_words);"
        ));
        assert!(header.contains(
            "int32_t subscript_rt_ctx_collect_step(subscript_rt_context* ctx, uint64_t budget_words);"
        ));
    }

    #[test]
    fn generated_file_provider_matches_the_rust_c_layout() {
        use crate::ffi::FileProvider;
        let header = render().expect("render host header");
        let fields = [
            "    size_t size;\n",
            "    void* userdata;\n",
            "    subscript_rt_file_read read;\n",
            "    subscript_rt_file_write write;\n",
            "} subscript_rt_file_provider;",
        ];
        let start = header
            .find("typedef struct subscript_rt_file_provider {\n")
            .expect("provider struct");
        let mut at = start;
        for field in fields {
            let found = header[at..].find(field).expect(field);
            at += found + field.len();
        }
        let pointer = std::mem::size_of::<usize>();
        assert_eq!(std::mem::offset_of!(FileProvider, size), 0);
        assert_eq!(std::mem::offset_of!(FileProvider, userdata), pointer);
        assert_eq!(std::mem::offset_of!(FileProvider, read), 2 * pointer);
        assert_eq!(std::mem::offset_of!(FileProvider, write), 3 * pointer);
        assert_eq!(std::mem::size_of::<FileProvider>(), 4 * pointer);
    }

    #[test]
    fn generated_host_header_documents_the_file_provider_contract() {
        let header = render().expect("render host header");
        let setter = header
            .find("void subscript_rt_ctx_set_file_provider(")
            .expect("setter");
        let comment = &header[header[..setter].rfind("/**").expect("setter comment")..setter];
        for text in [
            "A null pointer removes the provider.",
            "smaller than the current record disables the provider.",
            "Copies the provider record onto the",
            "before `subscript_init`",
        ] {
            assert!(comment.contains(text), "{text}");
        }
        assert!(header.contains("`data` can be NULL when `data_length` is 0."));
    }

    #[test]
    fn generated_host_header_documents_the_print_observer_contract() {
        let header = render().expect("render host header");
        assert!(header.contains("sink retains none of that line's bytes"));
        assert!(header.contains("valid only for the duration of the callback"));
        assert!(header.contains(
            "must not call any `subscript_rt_*` function taking that subscript_rt_context"
        ));
        assert!(header.contains("aliasing\n * violation and undefined behaviour"));
    }

    #[test]
    fn generated_host_header_documents_the_diagnostics_observer_contract() {
        let header = render().expect("render host header");
        assert!(header.contains(
            "#define SUBSCRIPT_RT_DIAGNOSTICS_ADVISORY_CALLBACK_USERDATA_FREE UINT32_C(1)"
        ));
        assert!(
            header.contains("#define SUBSCRIPT_RT_DIAGNOSTICS_ADVISORY_BINDING_COUNT UINT32_C(2)")
        );
        assert!(header.contains("typedef void (*subscript_rt_diagnostics_observer)"));
        assert!(header.contains("advisory does not trap, cancel, or otherwise change the release"));
        assert!(header.contains("must not\n * call back into script"));
        assert!(header.contains("registered-binding check entirely"));
        assert!(header.contains("Re-registering an existing\n * binding identity never advises"));
        assert!(header.contains("The threshold has literal semantics"));
    }

    #[test]
    fn generated_host_header_declares_the_callback_release_guarantee() {
        let header = render().expect("render host header");
        assert!(header.contains(
            "int32_t subscript_rt_ctx_callback_release(subscript_rt_context* ctx, \
             void* registration);"
        ));
        // The guarantee of §111 rule 5, and the two facts a host needs
        // beside it: what the call answers, and what it does not do.
        assert!(header.contains("the host starts no more calls through\n * this registration"));
        assert!(header.contains("Calls that already run can return"));
        assert!(
            header.contains("returns 1 when `registration` is an open registration of\n * `ctx`")
        );
        assert!(header.contains("it changes nothing and returns 0"));
        assert!(header.contains("never reads a pointer that\n * the set does not hold"));
        assert!(header.contains("does not free the userdata"));
    }

    /// §111 rule 5: every yes-or-no result of the header is `int32_t`,
    /// so the header takes no new include.
    #[test]
    fn generated_host_header_declares_no_c_bool() {
        let header = render().expect("render host header");
        assert!(!header.contains("stdbool"));
        let tokens: Vec<&str> = header
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .collect();
        assert!(
            !tokens.contains(&"bool") && !tokens.contains(&"_Bool"),
            "the header names a C bool type"
        );
        // The firing control: the reader finds the spellings the header
        // does use, so an empty token list cannot pass this test.
        assert!(tokens.contains(&"int32_t"));
        assert!(tokens.contains(&"stdint"));
    }

    #[test]
    fn generated_host_header_documents_freed_handle_diagnostics_threshold() {
        let header = render().expect("render host header");
        assert!(header.contains("Recommended freed-handle diagnostics retention budget"));
        assert!(header.contains("runtime does\n * not treat this value specially"));
        assert!(header.contains(
            "#define SUBSCRIPT_RT_FREED_HANDLE_DIAGNOSTICS_DEFAULT_MAX_RETAINED_BYTES \
             UINT64_C(1073741824)"
        ));
        assert!(header.contains("requested payload is at least"));
        assert!(header.contains("oldest retained allocations are evicted"));
        assert!(header.contains("bounded by `max_retained_bytes`"));
        assert!(header.contains("guaranteed for the most\n * recently retained frees"));
        assert!(header.contains("within the class\n * covered by the threshold"));
        assert!(header.contains("and best-effort otherwise"));
        assert!(header.contains("zero budget retains\n * nothing"));
        assert!(header.contains("`UINT64_MAX` is effectively unbounded"));
        assert!(header.contains("`max_retained_bytes` are ignored when `enabled` is 0"));
        assert!(!header.contains("grow without bound"));
        assert!(header.contains("setting is disabled by default"));
    }
    #[test]
    fn runtime_only_header_leaves_program_names_to_the_checker() {
        let runtime = super::render().unwrap();
        assert!(runtime.contains("subscript_rt_ctx_new(void)"));
        assert!(runtime.contains("void subscript_init("));
        assert!(!runtime.contains("void subscript_export_main("));
    }
}
