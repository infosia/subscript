use super::*;
use subscript_compiler::check_program;

#[test]
fn posix_feature_arguments_match_the_host_contract() {
    let expected: &[&str] = if cfg!(target_os = "linux") {
        &["-D_POSIX_C_SOURCE=199309L"]
    } else {
        &[]
    };
    assert_eq!(super::posix_feature_arguments(), expected);
}

#[test]
fn c11_optimized_flags_carry_the_posix_feature_test_only_for_unix_on_linux() {
    let mut unix = Command::new("cc");
    add_c11_optimized_flags(&mut unix, CCompilerStyle::Unix);
    let expected: &[&str] = if cfg!(target_os = "linux") {
        &[
            "-std=c11",
            "-O2",
            "-fwrapv",
            "-ffp-contract=off",
            "-D_POSIX_C_SOURCE=199309L",
        ]
    } else {
        &["-std=c11", "-O2", "-fwrapv", "-ffp-contract=off"]
    };
    assert_eq!(unix.get_args().collect::<Vec<_>>(), expected);

    let mut msvc = Command::new("cl");
    add_c11_optimized_flags(&mut msvc, CCompilerStyle::Msvc);
    assert_eq!(
        msvc.get_args().collect::<Vec<_>>(),
        [
            "/nologo",
            "/std:c11",
            "/O2",
            "/utf-8",
            "/fp:strict",
            "/we4028",
            "/we4029"
        ]
    );
}

fn sources(src: &str) -> Vec<SourceFile> {
    vec![SourceFile::new("test.ts", src)]
}

#[test]
fn aot_entry_without_host_hooks_is_byte_identical_to_the_standing_entry() {
    let generated = aot_entry_with_host_hooks(None, None, None).expect("generate entry");
    assert_eq!(generated.as_bytes(), AOT_ENTRY_C.as_bytes());
}

#[test]
fn aot_entry_host_hooks_are_optional_and_independent() {
    const INIT: &str = "fixture_pre_init";
    const PRE: &str = "fixture_pre_entry";
    const POST: &str = "fixture_post_run";
    for mask in 0..8u8 {
        let init = (mask & 1 != 0).then_some(INIT);
        let pre = (mask & 2 != 0).then_some(PRE);
        let post = (mask & 4 != 0).then_some(POST);
        let entry = aot_entry_with_host_hooks(init, pre, post).expect("generate entry");
        for (name, hook) in [(INIT, init), (PRE, pre), (POST, post)] {
            assert_eq!(
                entry.contains(&format!("extern void {name}(")),
                hook.is_some()
            );
            assert_eq!(entry.contains(&format!("    {name}(ctx);")), hook.is_some());
        }
    }

    let entry =
        aot_entry_with_host_hooks(Some(INIT), Some(PRE), Some(POST)).expect("generate entry");
    let created = entry
        .find("    subscript_rt_ctx_set_print_observer(ctx,")
        .expect("Context creation");
    let pre_init = entry
        .find("    fixture_pre_init(ctx);")
        .expect("pre-init hook");
    let init = entry
        .find("    call_script_entry(ctx, subscript_init);")
        .expect("initializer call");
    let pre = entry.find("    fixture_pre_entry(ctx);").expect("pre hook");
    let main_guard = entry
        .find("    if (subscript_rt_ctx_trap_kind(ctx) == 0) {")
        .expect("main trap guard");
    assert!(created < pre_init && pre_init < init && init < pre && pre < main_guard);

    let pump = entry
        .find("    while (subscript_rt_ctx_trap_kind(ctx) == 0 &&")
        .expect("async pump");
    let post = entry.find("    fixture_post_run(ctx);").expect("post hook");
    let output = entry.find("    uint64_t len = 0;").expect("output capture");
    let release = entry
        .find("    subscript_rt_ctx_release(ctx);")
        .expect("Context release");
    assert!(pump < post && post < output && output < release);
}

#[test]
fn aot_entry_declares_a_hook_named_twice_once() {
    let entry = aot_entry_with_host_hooks(Some("same_hook"), Some("same_hook"), None)
        .expect("generate entry");
    assert_eq!(entry.matches("extern void same_hook(").count(), 1);
    assert_eq!(entry.matches("    same_hook(ctx);").count(), 2);
}

#[test]
fn aot_entry_rejects_non_identifier_host_hook_names() {
    for hooks in [
        (Some("bad-hook"), None, None),
        (None, Some("bad-hook"), None),
        (None, None, Some("bad-hook")),
    ] {
        assert!(matches!(
            aot_entry_with_host_hooks(hooks.0, hooks.1, hooks.2),
            Err(RunError::Internal(message)) if message.contains("not a C identifier")
        ));
    }
}

/// Builds an `Output` with the two streams. [`tool_output_report`]
/// reads no status, so the default status is enough.
fn tool_output(stdout: &str, stderr: &str) -> std::process::Output {
    std::process::Output {
        status: std::process::ExitStatus::default(),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

#[test]
fn tool_output_report_keeps_the_stream_that_spoke() {
    // MSVC `cl` reports on stdout; a stderr-only report loses this.
    let msvc = tool_output("host.h(12): error C2146: syntax error\n", "");
    assert_eq!(
        tool_output_report(&msvc),
        "--- stdout ---\nhost.h(12): error C2146: syntax error\n"
    );

    let unix = tool_output("", "host.h:12:5: error: expected ';'\n");
    assert_eq!(
        tool_output_report(&unix),
        "--- stderr ---\nhost.h:12:5: error: expected ';'\n"
    );
}

#[test]
fn tool_output_report_labels_both_streams_and_ends_every_line() {
    let both = tool_output("out line", "err line");
    assert_eq!(
        tool_output_report(&both),
        "--- stdout ---\nout line\n--- stderr ---\nerr line\n"
    );
}

#[test]
fn tool_output_report_names_a_silent_command() {
    let silent = tool_output("", "   \n");
    assert_eq!(
        tool_output_report(&silent),
        "(the command printed nothing)\n"
    );
}

#[test]
fn public_toolchain_api_carries_the_ship_contract() -> Result<(), String> {
    assert!(!CCompilerStyle::Unix.is_msvc());
    assert!(CCompilerStyle::Msvc.is_msvc());

    let mut unix = Command::new("cc");
    add_c11_optimized_flags(&mut unix, CCompilerStyle::Unix);
    add_object_directory(&mut unix, Path::new("objects"), CCompilerStyle::Unix);
    add_executable_output(&mut unix, Path::new("program"), CCompilerStyle::Unix);
    let expected: &[&str] = if cfg!(target_os = "linux") {
        &[
            "-std=c11",
            "-O2",
            "-fwrapv",
            "-ffp-contract=off",
            "-D_POSIX_C_SOURCE=199309L",
            "-o",
            "program",
        ]
    } else {
        &[
            "-std=c11",
            "-O2",
            "-fwrapv",
            "-ffp-contract=off",
            "-o",
            "program",
        ]
    };
    assert_eq!(unix.get_args().collect::<Vec<_>>(), expected);
    assert_eq!(
        include_directory_arg(CCompilerStyle::Unix, Path::new("include")),
        OsString::from("-Iinclude")
    );

    let mut msvc = Command::new("cl");
    add_c11_optimized_flags(&mut msvc, CCompilerStyle::Msvc);
    add_object_directory(&mut msvc, Path::new("objects"), CCompilerStyle::Msvc);
    add_executable_output(&mut msvc, Path::new("program.exe"), CCompilerStyle::Msvc);
    let msvc_args = msvc
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert_eq!(
        &msvc_args[..7],
        [
            "/nologo",
            "/std:c11",
            "/O2",
            "/utf-8",
            "/fp:strict",
            "/we4028",
            "/we4029"
        ]
    );
    assert!(msvc_args[7].starts_with("/Fo:objects"));
    assert_eq!(&msvc_args[8..], ["/Fe:program.exe", "-link"]);
    assert_eq!(
        include_directory_arg(CCompilerStyle::Msvc, Path::new("include")),
        OsString::from("/Iinclude")
    );

    assert!(matches!(
        runtime_staticlib_name(),
        "libsubscript_runtime.a" | "subscript_runtime.lib"
    ));
    assert_eq!(
        WINDOWS_SYSTEM_LIBRARIES,
        ["kernel32", "ntdll", "userenv", "ws2_32", "dbghelp"]
    );
    assert_eq!(
        system_library_arguments(SystemLibraryPlatform::Windows, CCompilerStyle::Msvc),
        [
            "kernel32.lib",
            "ntdll.lib",
            "userenv.lib",
            "ws2_32.lib",
            "dbghelp.lib",
        ]
        .map(OsString::from)
    );
    assert_eq!(
        system_library_arguments(SystemLibraryPlatform::Windows, CCompilerStyle::Unix),
        [
            "-lkernel32",
            "-lntdll",
            "-luserenv",
            "-lws2_32",
            "-ldbghelp",
        ]
        .map(OsString::from)
    );
    assert_eq!(
        system_library_arguments(SystemLibraryPlatform::Linux, CCompilerStyle::Unix),
        [
            "-lm",
            "-ldl",
            "-lpthread",
            "-lrt",
            "-lutil",
            "-lgcc_s",
            "-lc",
        ]
        .map(OsString::from)
    );
    assert!(
        system_library_arguments(SystemLibraryPlatform::MacOs, CCompilerStyle::Unix).is_empty()
    );
    assert_eq!(
        runtime_system_libraries(CCompilerStyle::Unix),
        system_library_arguments(
            if cfg!(target_os = "windows") {
                SystemLibraryPlatform::Windows
            } else if cfg!(target_os = "macos") {
                SystemLibraryPlatform::MacOs
            } else if cfg!(unix) {
                SystemLibraryPlatform::Linux
            } else {
                SystemLibraryPlatform::Other
            },
            CCompilerStyle::Unix
        )
    );

    let compiler = host_c_compiler().map_err(|error| error.to_string())?;
    assert!(!compiler.program().is_empty());
    assert_eq!(
        compiler.style(),
        if cfg!(all(windows, target_env = "msvc")) {
            CCompilerStyle::Msvc
        } else {
            CCompilerStyle::Unix
        }
    );
    assert_eq!(compiler.command().get_program(), compiler.program());
    Ok(())
}

#[test]
fn unreferenced_code_removal_follows_the_platform_and_the_style() {
    for platform in [
        SystemLibraryPlatform::Windows,
        SystemLibraryPlatform::Linux,
        SystemLibraryPlatform::MacOs,
        SystemLibraryPlatform::Other,
    ] {
        assert_eq!(
            unreferenced_code_removal_for(platform, CCompilerStyle::Msvc),
            ["/OPT:REF"]
        );
    }
    assert_eq!(
        unreferenced_code_removal_for(SystemLibraryPlatform::MacOs, CCompilerStyle::Unix),
        ["-Wl,-dead_strip"]
    );
    for platform in [SystemLibraryPlatform::Linux, SystemLibraryPlatform::Windows] {
        assert_eq!(
            unreferenced_code_removal_for(platform, CCompilerStyle::Unix),
            ["-Wl,--gc-sections"]
        );
    }
    assert!(
        unreferenced_code_removal_for(SystemLibraryPlatform::Other, CCompilerStyle::Unix)
            .is_empty()
    );
    assert_eq!(
        unreferenced_code_removal_arguments(CCompilerStyle::Unix),
        unreferenced_code_removal_for(host_link_platform(), CCompilerStyle::Unix)
    );

    // `/OPT:REF` is a linker option, so it must follow the `-link` marker.
    let mut msvc = Command::new("cl");
    add_executable_output(&mut msvc, Path::new("program.exe"), CCompilerStyle::Msvc);
    msvc.args(unreferenced_code_removal_arguments(CCompilerStyle::Msvc));
    assert_eq!(
        msvc.get_args().collect::<Vec<_>>(),
        ["/Fe:program.exe", "-link", "/OPT:REF"]
    );
}

/// The ship link removes unreferenced code (compiler.md §192 acceptance 2).
///
/// The test reads the executable that `build_c_aot` links. The control
/// links the same `program.c` and `entry.c` by hand without the flag. The
/// bound is a ratio: an ELF executable keeps the DWARF of its live
/// members, so an absolute bound does not hold on Linux. The test
/// compares the loaded size, because GNU ld keeps the DWARF of the
/// sections that `--gc-sections` removes.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn ship_link_is_at_most_half_the_control_link() {
    let files = sources("export function main(): void {\n  print(\"size\");\n}\n");
    let linked = build_c_aot(&files, RunConfig::default()).expect("ship link");
    let removed = loaded_size(&linked.executable);

    let dir = &linked.directory.path;
    let control_path = dir.join("control");
    let cc = host_c_compiler().expect("resolve C compiler");
    let mut command = cc.command();
    add_c11_optimized_flags(&mut command, cc.style());
    command
        .arg(include_directory_arg(cc.style(), dir))
        .arg(dir.join("program.c"))
        .arg(dir.join("entry.c"))
        .arg(runtime_staticlib().expect("runtime staticlib"))
        .args(runtime_system_libraries(cc.style()));
    add_executable_output(&mut command, &control_path, cc.style());
    let compile = command.output().expect("run C compiler");
    assert!(
        compile.status.success(),
        "linking the control failed:\n{}",
        tool_output_report(&compile)
    );
    let control = loaded_size(&control_path);
    assert!(
        removed.saturating_mul(2) <= control,
        "ship link loaded size is {removed} bytes, control link loaded size is {control} bytes"
    );
}

/// The loaded size of an ELF64 little-endian executable: the sum of
/// `sh_size` over the sections with `SHF_ALLOC` set whose type is not
/// `SHT_NOBITS`. The test fails if the file is not ELF64 little-endian,
/// or if a header is out of bounds.
#[cfg(target_os = "linux")]
fn loaded_size(path: &Path) -> u64 {
    const SHF_ALLOC: u64 = 0x2;
    const SHT_NOBITS: u32 = 8;
    let bytes =
        std::fs::read(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let field = |offset: usize, len: usize| -> &[u8] {
        offset
            .checked_add(len)
            .and_then(|end| bytes.get(offset..end))
            .unwrap_or_else(|| {
                panic!(
                    "{}: header field at {offset} is out of bounds",
                    path.display()
                )
            })
    };
    let u16_at =
        |offset: usize| u16::from_le_bytes(field(offset, 2).try_into().expect("two bytes"));
    let u32_at =
        |offset: usize| u32::from_le_bytes(field(offset, 4).try_into().expect("four bytes"));
    let u64_at =
        |offset: usize| u64::from_le_bytes(field(offset, 8).try_into().expect("eight bytes"));
    // e_ident: magic, EI_CLASS = ELFCLASS64 (2), EI_DATA = ELFDATA2LSB (1).
    assert!(
        bytes.len() >= 64 && bytes[..4] == *b"\x7fELF" && bytes[4] == 2 && bytes[5] == 1,
        "{} is not an ELF64 little-endian file",
        path.display()
    );
    let to_usize = |value: u64| {
        usize::try_from(value)
            .unwrap_or_else(|_| panic!("{}: header value {value} is out of bounds", path.display()))
    };
    let shoff = to_usize(u64_at(0x28));
    let shentsize = usize::from(u16_at(0x3a));
    let shnum = usize::from(u16_at(0x3c));
    assert!(
        shentsize >= 64,
        "{}: e_shentsize {shentsize} is less than 64",
        path.display()
    );
    let mut size = 0u64;
    for index in 0..shnum {
        let header = index
            .checked_mul(shentsize)
            .and_then(|offset| offset.checked_add(shoff))
            .unwrap_or_else(|| {
                panic!(
                    "{}: section header {index} is out of bounds",
                    path.display()
                )
            });
        let sh_type = u32_at(header + 4);
        let sh_flags = u64_at(header + 8);
        let sh_size = u64_at(header + 0x20);
        if sh_flags & SHF_ALLOC != 0 && sh_type != SHT_NOBITS {
            size = size.saturating_add(sh_size);
        }
    }
    size
}

/// The loaded size of a Mach-O executable: the file size.
#[cfg(target_os = "macos")]
fn loaded_size(path: &Path) -> u64 {
    std::fs::metadata(path)
        .unwrap_or_else(|error| panic!("size of {}: {error}", path.display()))
        .len()
}

/// The ELF reader counts only the allocated sections that occupy file
/// space, and it rejects a file that is not ELF.
#[cfg(target_os = "linux")]
#[test]
fn loaded_size_sums_the_allocated_sections_that_occupy_the_file() {
    // ELF64 header (64 bytes), then three section headers of 64 bytes.
    let section = |sh_type: u32, sh_flags: u64, sh_size: u64| {
        let mut header = vec![0u8; 64];
        header[4..8].copy_from_slice(&sh_type.to_le_bytes());
        header[8..16].copy_from_slice(&sh_flags.to_le_bytes());
        header[0x20..0x28].copy_from_slice(&sh_size.to_le_bytes());
        header
    };
    let mut elf = vec![0u8; 64];
    elf[..4].copy_from_slice(b"\x7fELF");
    elf[4] = 2; // ELFCLASS64
    elf[5] = 1; // ELFDATA2LSB
    elf[6] = 1; // EV_CURRENT
    elf[0x28..0x30].copy_from_slice(&64u64.to_le_bytes()); // e_shoff
    elf[0x3a..0x3c].copy_from_slice(&64u16.to_le_bytes()); // e_shentsize
    elf[0x3c..0x3e].copy_from_slice(&3u16.to_le_bytes()); // e_shnum
    elf.extend(section(1, 0x2, 0x123)); // SHT_PROGBITS, SHF_ALLOC
    elf.extend(section(8, 0x3, 0x4000)); // SHT_NOBITS, SHF_ALLOC | SHF_WRITE
    elf.extend(section(1, 0, 0x777)); // SHT_PROGBITS, not allocated

    let dir = TempDir::new("loaded-size-test").expect("temp dir");
    let elf_path = dir.path.join("minimal.elf");
    write_file(&elf_path, &elf).expect("write minimal.elf");
    assert_eq!(loaded_size(&elf_path), 0x123);

    let text_path = dir.path.join("not-elf.txt");
    write_file(&text_path, b"not an executable").expect("write not-elf.txt");
    let failure = std::panic::catch_unwind(|| loaded_size(&text_path))
        .expect_err("a file that is not ELF fails");
    let message = failure
        .downcast_ref::<String>()
        .map(String::as_str)
        .unwrap_or_default();
    assert!(
        message.contains("is not an ELF64 little-endian file"),
        "unexpected failure message: {message:?}"
    );
}

/// Drives the emitted-C ship tier with a test-specific C host entry.
/// The compile/link flags and runtime inputs are exactly the ones used
/// by `run_c_aot`; only the host driver source differs.
fn run_c_aot_with_entry(files: &[SourceFile], entry: &str) -> std::process::Output {
    let hir = check_program(files).expect("test program checks");
    let program = crate::emit_c(&hir).expect("emit ship C");
    run_c_program_with_entry(&program, entry)
}

/// Compiles emitted C and runs it with a test host entry.
pub(crate) fn run_c_program_with_entry(
    program: &crate::cemit::CProgram,
    entry: &str,
) -> std::process::Output {
    let staticlib = runtime_staticlib().expect("runtime staticlib");
    let dir = TempDir::new("host-api-test").expect("temp dir");
    let src_path = dir.path.join("program.c");
    let entry_path = dir.path.join("entry.c");
    let metadata_path = dir.path.join("allocation-metadata.h");
    let exe_path = dir
        .path
        .join(format!("program{}", std::env::consts::EXE_SUFFIX));
    write_file(&src_path, program.source.as_bytes()).expect("write program.c");
    write_file(&dir.path.join("program.h"), program.host_header.as_bytes()).unwrap();
    write_file(&entry_path, entry.as_bytes()).expect("write entry.c");
    write_file(
        &metadata_path,
        program.allocation_metadata_header.as_bytes(),
    )
    .expect("write allocation-metadata.h");

    let cc = host_c_compiler().expect("resolve C compiler");
    let mut command = cc.command();
    add_c11_optimized_flags(&mut command, cc.style());
    if cc.style().is_msvc() {
        command
            .arg(msvc_object_directory_arg(&dir.path))
            .arg("/I")
            .arg(&dir.path);
    } else {
        command.arg("-I").arg(&dir.path);
    }
    command
        .arg(&src_path)
        .arg(&entry_path)
        .arg(&staticlib)
        .args(runtime_system_libraries(cc.style()));
    if !cfg!(any(windows, target_os = "macos")) {
        command.arg("-pthread");
    }
    add_executable_output(&mut command, &exe_path, cc.style());
    command.args(unreferenced_code_removal_arguments(cc.style()));
    let compile = command.output().expect("run C compiler");
    assert!(
        compile.status.success(),
        "compiling/linking test host failed:\n{}",
        tool_output_report(&compile)
    );
    Command::new(&exe_path).output().expect("run test host")
}

const MODULE_STATE_ISOLATION_SOURCE: &str = "let counter: i32 = 0;\n\
         export function advance(): void {\n\
         \x20 counter += 1;\n\
         \x20 print(`${counter}`);\n\
         }\n\
         export function main(): void {}\n";

fn run_dev_module_state_reference() -> Vec<u8> {
    let program = sources(MODULE_STATE_ISOLATION_SOURCE);
    let mut session = crate::ReloadSession::new(&program).expect("create dev session");
    session.call_export("advance").expect("first dev call");
    session.call_export("advance").expect("second dev call");
    session.take_output()
}

#[test]
fn module_state_is_isolated_between_concurrent_contexts_in_both_tiers() {
    let reference = run_dev_module_state_reference();
    assert_eq!(reference, b"1\n2\n", "single-Context reference");

    let threads: Vec<_> = (0..2)
        .map(|_| std::thread::spawn(run_dev_module_state_reference))
        .collect();
    let dev_outputs: Vec<Vec<u8>> = threads
        .into_iter()
        .map(|thread| thread.join().expect("join dev Context thread"))
        .collect();
    for (index, output) in dev_outputs.iter().enumerate() {
        assert_eq!(output, &reference, "dev Context {index} output");
    }

    let program = sources(MODULE_STATE_ISOLATION_SOURCE);
    let entry = host_entry(
            r#"
#include <stdio.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#else
#include <pthread.h>
#endif


struct worker_result {
    uint8_t stdout_bytes[32];
    uint64_t stdout_len;
    int error;
};

static void call_entry(subscript_rt_context* ctx, subscript_main_entry entry) {
    subscript_rt_ctx_enter_script(ctx);
    entry(ctx);
    subscript_rt_ctx_exit_script(ctx);
}

#ifdef _WIN32
struct worker_args {
    int id;
    HANDLE init_done;
    HANDLE all_initialized;
    HANDLE turns[4];
    volatile LONG* ready;
    struct worker_result* result;
};

static DWORD WINAPI run_worker(LPVOID raw) {
    struct worker_args* args = (struct worker_args*)raw;
    subscript_rt_context* ctx = subscript_rt_ctx_new();
    if (ctx == NULL) {
        args->result->error = 1;
        return 0;
    }
    if (args->id == 1) WaitForSingleObject(args->init_done, INFINITE);
    call_entry(ctx, subscript_init);
    if (args->id == 0) SetEvent(args->init_done);
    if (InterlockedIncrement(args->ready) == 2) SetEvent(args->all_initialized);
    WaitForSingleObject(args->all_initialized, INFINITE);

    for (int round = 0; round < 2; ++round) {
        const int turn = round * 2 + args->id;
        WaitForSingleObject(args->turns[turn], INFINITE);
        call_entry(ctx, subscript_export_advance);
        if (turn + 1 < 4) SetEvent(args->turns[turn + 1]);
    }

    args->result->stdout_len = 0;
    const uint8_t* bytes = subscript_rt_ctx_stdout(ctx, &args->result->stdout_len);
    if (args->result->stdout_len > sizeof args->result->stdout_bytes) {
        args->result->error = 2;
    } else if (args->result->stdout_len > 0) {
        memcpy(args->result->stdout_bytes, bytes, (size_t)args->result->stdout_len);
    }
    if (subscript_rt_ctx_trap_kind(ctx) != 0) args->result->error = 3;
    subscript_rt_ctx_release(ctx);
    return 0;
}
#else
struct coordinator {
    pthread_mutex_t mutex;
    pthread_cond_t condition;
    int init_done;
    int ready;
    int turn;
};

struct worker_args {
    int id;
    struct coordinator* coordinator;
    struct worker_result* result;
};

static void* run_worker(void* raw) {
    struct worker_args* args = (struct worker_args*)raw;
    struct coordinator* coordinator = args->coordinator;
    subscript_rt_context* ctx = subscript_rt_ctx_new();
    if (ctx == NULL) {
        args->result->error = 1;
        return NULL;
    }

    pthread_mutex_lock(&coordinator->mutex);
    while (args->id == 1 && !coordinator->init_done) {
        pthread_cond_wait(&coordinator->condition, &coordinator->mutex);
    }
    pthread_mutex_unlock(&coordinator->mutex);
    call_entry(ctx, subscript_init);
    pthread_mutex_lock(&coordinator->mutex);
    if (args->id == 0) coordinator->init_done = 1;
    coordinator->ready += 1;
    pthread_cond_broadcast(&coordinator->condition);
    while (coordinator->ready != 2) {
        pthread_cond_wait(&coordinator->condition, &coordinator->mutex);
    }
    pthread_mutex_unlock(&coordinator->mutex);

    for (int round = 0; round < 2; ++round) {
        const int expected_turn = round * 2 + args->id;
        pthread_mutex_lock(&coordinator->mutex);
        while (coordinator->turn != expected_turn) {
            pthread_cond_wait(&coordinator->condition, &coordinator->mutex);
        }
        pthread_mutex_unlock(&coordinator->mutex);
        call_entry(ctx, subscript_export_advance);
        pthread_mutex_lock(&coordinator->mutex);
        coordinator->turn += 1;
        pthread_cond_broadcast(&coordinator->condition);
        pthread_mutex_unlock(&coordinator->mutex);
    }

    args->result->stdout_len = 0;
    const uint8_t* bytes = subscript_rt_ctx_stdout(ctx, &args->result->stdout_len);
    if (args->result->stdout_len > sizeof args->result->stdout_bytes) {
        args->result->error = 2;
    } else if (args->result->stdout_len > 0) {
        memcpy(args->result->stdout_bytes, bytes, (size_t)args->result->stdout_len);
    }
    if (subscript_rt_ctx_trap_kind(ctx) != 0) args->result->error = 3;
    subscript_rt_ctx_release(ctx);
    return NULL;
}
#endif

static int compare_result(
    const struct worker_result* result,
    const uint8_t* reference,
    uint64_t reference_len,
    int index) {
    if (result->error != 0 || result->stdout_len != reference_len ||
        memcmp(result->stdout_bytes, reference, (size_t)reference_len) != 0) {
        fprintf(stderr, "Context %d stdout: ", index);
        fwrite(result->stdout_bytes, 1, (size_t)result->stdout_len, stderr);
        fprintf(stderr, "single-Context reference: ");
        fwrite(reference, 1, (size_t)reference_len, stderr);
        return 30 + index;
    }
    return 0;
}

int main(void) {
    uint8_t reference[32];
    uint64_t reference_len = 0;
    subscript_rt_context* reference_ctx = subscript_rt_ctx_new();
    if (reference_ctx == NULL) return 2;
    call_entry(reference_ctx, subscript_init);
    call_entry(reference_ctx, subscript_export_advance);
    call_entry(reference_ctx, subscript_export_advance);
    const uint8_t* reference_bytes = subscript_rt_ctx_stdout(reference_ctx, &reference_len);
    if (reference_len > sizeof reference) return 3;
    memcpy(reference, reference_bytes, (size_t)reference_len);
    subscript_rt_ctx_release(reference_ctx);

    struct worker_result results[2] = {0};
#ifdef _WIN32
    volatile LONG ready = 0;
    HANDLE init_done = CreateEvent(NULL, TRUE, FALSE, NULL);
    HANDLE all_initialized = CreateEvent(NULL, TRUE, FALSE, NULL);
    HANDLE turns[4];
    for (int i = 0; i < 4; ++i) turns[i] = CreateEvent(NULL, FALSE, i == 0, NULL);
    struct worker_args args[2] = {
        {0, init_done, all_initialized, {turns[0], turns[1], turns[2], turns[3]}, &ready, &results[0]},
        {1, init_done, all_initialized, {turns[0], turns[1], turns[2], turns[3]}, &ready, &results[1]},
    };
    HANDLE threads[2] = {
        CreateThread(NULL, 0, run_worker, &args[0], 0, NULL),
        CreateThread(NULL, 0, run_worker, &args[1], 0, NULL),
    };
    WaitForMultipleObjects(2, threads, TRUE, INFINITE);
    for (int i = 0; i < 2; ++i) CloseHandle(threads[i]);
    CloseHandle(init_done);
    CloseHandle(all_initialized);
    for (int i = 0; i < 4; ++i) CloseHandle(turns[i]);
#else
    struct coordinator coordinator = {
        PTHREAD_MUTEX_INITIALIZER, PTHREAD_COND_INITIALIZER, 0, 0, 0
    };
    struct worker_args args[2] = {
        {0, &coordinator, &results[0]},
        {1, &coordinator, &results[1]},
    };
    pthread_t threads[2];
    if (pthread_create(&threads[0], NULL, run_worker, &args[0]) != 0) return 4;
    if (pthread_create(&threads[1], NULL, run_worker, &args[1]) != 0) return 5;
    pthread_join(threads[0], NULL);
    pthread_join(threads[1], NULL);
    pthread_cond_destroy(&coordinator.condition);
    pthread_mutex_destroy(&coordinator.mutex);
#endif

    int comparison = compare_result(&results[0], reference, reference_len, 0);
    if (comparison != 0) return comparison;
    comparison = compare_result(&results[1], reference, reference_len, 1);
    if (comparison != 0) return comparison;
    return 0;
}
"#, &crate::emit_c_without_main(&check_program(&program).unwrap()).unwrap().host_header).unwrap();
    let run = run_c_aot_with_entry(&program, &entry);
    assert!(
        run.status.success(),
        "ship concurrent host exited with {}: {}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn ship_c_host_trap_observer_and_clear_api_preserve_unwind_semantics() {
    let program = sources(
        "let calls: i32 = 0;\n\
             export function main(): void {\n\
               calls += 1;\n\
               print(`start:${calls}`);\n\
               if (calls === 1) {\n\
                 const failed: i32 = JSON.parse<i32>(\"nope\");\n\
                 print(`${failed}`);\n\
               }\n\
               print(\"done\");\n\
             }\n",
    );
    let entry = host_entry(
        r#"
#include <stdio.h>
#include <string.h>

struct observed_trap {
    uint32_t calls;
    uint32_t kind;
    uint32_t pos_id;
    const uint8_t* message;
    uint64_t message_len;
};

static void observe(
    void* userdata, uint32_t kind, uint32_t pos_id,
    const uint8_t* message, uint64_t message_len) {
    struct observed_trap* observed = (struct observed_trap*)userdata;
    observed->calls += 1;
    observed->kind = kind;
    observed->pos_id = pos_id;
    observed->message = message;
    observed->message_len = message_len;
}

static int fail(subscript_rt_context* ctx, int code) {
    subscript_rt_ctx_release(ctx);
    return code;
}

static void call_entry(subscript_rt_context* ctx, subscript_main_entry entry) {
    subscript_rt_ctx_enter_script(ctx);
    entry(ctx);
    subscript_rt_ctx_exit_script(ctx);
}

int main(void) {
    subscript_rt_context* ctx = subscript_rt_ctx_new();
    if (ctx == NULL) return 2;
    struct observed_trap observed = {0};
    subscript_rt_ctx_set_trap_observer(ctx, observe, &observed);
    call_entry(ctx, subscript_init);
    call_entry(ctx, subscript_export_main);

    if (observed.calls != 1) return fail(ctx, 10);
    uint32_t kind = subscript_rt_ctx_trap_kind(ctx);
    uint32_t pos_id = subscript_rt_ctx_trap_pos_id(ctx);
    uint64_t message_len = 0;
    const uint8_t* message = subscript_rt_ctx_trap_message(ctx, &message_len);
    if (kind == 0) return fail(ctx, 11);
    if (observed.kind != kind || observed.pos_id != pos_id) return fail(ctx, 12);
    if (observed.message != message || observed.message_len != message_len) return fail(ctx, 13);
    if (memcmp(observed.message, message, (size_t)message_len) != 0) return fail(ctx, 14);

    const uint64_t live_before = subscript_rt_ctx_live_allocations(ctx);
    const uint64_t bytes_before = subscript_rt_ctx_live_bytes(ctx);
    const uint64_t reserved_before = subscript_rt_ctx_reserved_bytes(ctx);
    subscript_rt_ctx_enter_script(ctx);
    const int cleared_while_live = subscript_rt_ctx_clear_trap(ctx);
    subscript_rt_ctx_exit_script(ctx);
    if (cleared_while_live != 0) return fail(ctx, 15);
    if (subscript_rt_ctx_clear_trap(ctx) != 1) return fail(ctx, 16);
    if (subscript_rt_ctx_live_allocations(ctx) != live_before ||
        subscript_rt_ctx_live_bytes(ctx) != bytes_before ||
        subscript_rt_ctx_reserved_bytes(ctx) != reserved_before) return fail(ctx, 17);
    if (subscript_rt_ctx_trap_kind(ctx) != 0) return fail(ctx, 18);
    call_entry(ctx, subscript_export_main);
    if (subscript_rt_ctx_trap_kind(ctx) != 0) return fail(ctx, 19);
    if (observed.calls != 1) return fail(ctx, 20);

    uint64_t stdout_len = 0;
    const uint8_t* stdout_bytes = subscript_rt_ctx_stdout(ctx, &stdout_len);
    if (stdout_len > 0) fwrite(stdout_bytes, 1, (size_t)stdout_len, stdout);
    subscript_rt_ctx_release(ctx);

    subscript_rt_context* cleared_ctx = subscript_rt_ctx_new();
    if (cleared_ctx == NULL) return 3;
    struct observed_trap cleared = {0};
    subscript_rt_ctx_set_trap_observer(cleared_ctx, observe, &cleared);
    subscript_rt_ctx_set_trap_observer(cleared_ctx, NULL, NULL);
    call_entry(cleared_ctx, subscript_init);
    call_entry(cleared_ctx, subscript_export_main);
    if (subscript_rt_ctx_trap_kind(cleared_ctx) == 0) return fail(cleared_ctx, 21);
    if (cleared.calls != 0) return fail(cleared_ctx, 22);
    subscript_rt_ctx_release(cleared_ctx);
    return 0;
}
"#,
        &crate::emit_c_without_main(&check_program(&program).unwrap())
            .unwrap()
            .host_header,
    )
    .unwrap();
    let run = run_c_aot_with_entry(&program, &entry);
    assert!(
        run.status.success(),
        "ship host exited with {}: {}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        run.stdout, b"start:1\nstart:2\ndone\n",
        "the first call must unwind and the cleared second call must finish"
    );
}

#[test]
fn ship_c_corpus_output_is_byte_identical_with_an_observer_registered() {
    let source = include_str!("../../corpus/accept/a01-hello.ts");
    let program = [SourceFile::new("a01-hello.ts", source)];
    let without = run_c_aot(&program).expect("a01 without observer");
    let entry = host_entry(
        r#"
#include <stdio.h>

static void observe(
    void* userdata, uint32_t kind, uint32_t pos_id,
    const uint8_t* message, uint64_t message_len) {
    (void)kind;
    (void)pos_id;
    (void)message;
    (void)message_len;
    *(uint32_t*)userdata += 1;
}

int main(void) {
    subscript_rt_context* ctx = subscript_rt_ctx_new();
    if (ctx == NULL) return 2;
    uint32_t calls = 0;
    subscript_rt_ctx_set_trap_observer(ctx, observe, &calls);
    subscript_rt_ctx_enter_script(ctx);
    subscript_init(ctx);
    subscript_rt_ctx_exit_script(ctx);
    subscript_rt_ctx_enter_script(ctx);
    subscript_export_main(ctx);
    subscript_rt_ctx_exit_script(ctx);
    if (subscript_rt_ctx_trap_kind(ctx) != 0 || calls != 0) {
        subscript_rt_ctx_release(ctx);
        return 3;
    }
    uint64_t len = 0;
    const uint8_t* bytes = subscript_rt_ctx_stdout(ctx, &len);
    if (len > 0) fwrite(bytes, 1, (size_t)len, stdout);
    subscript_rt_ctx_release(ctx);
    return 0;
}
"#,
        &crate::emit_c_without_main(&check_program(&program).unwrap())
            .unwrap()
            .host_header,
    )
    .unwrap();
    let with = run_c_aot_with_entry(&program, &entry);
    assert!(
        with.status.success(),
        "ship observer host exited with {}: {}",
        with.status,
        String::from_utf8_lossy(&with.stderr)
    );
    assert_eq!(with.stdout, without, "observer changed a01 stdout bytes");
    assert_eq!(with.stdout, b"hello\n");
}

#[test]
fn host_memory_accounting_agrees_on_count_and_measures_tier_bytes() {
    let program = sources(
        "class Cell {\n\
               value: i32;\n\
               constructor(value: i32) { this.value = value; }\n\
             }\n\
             export function main(): void {\n\
               const first: Cell = new Cell(1);\n\
               const deleted: Cell = new Cell(2);\n\
               const last: Cell = new Cell(first.value + 2);\n\
               Context.free(deleted);\n\
               if (last.value === 0) { print(\"unreachable\"); }\n\
             }\n",
    );
    let dev = crate::jit::memory_accounting_after_run(&program).expect("dev accounting");
    let entry = host_entry(
        r#"
#include <stdio.h>

static void call_entry(subscript_rt_context* ctx, subscript_main_entry entry) {
    subscript_rt_ctx_enter_script(ctx);
    entry(ctx);
    subscript_rt_ctx_exit_script(ctx);
}

int main(void) {
    subscript_rt_context* ctx = subscript_rt_ctx_new();
    if (ctx == NULL) return 2;
    call_entry(ctx, subscript_init);
    if (subscript_rt_ctx_trap_kind(ctx) == 0) call_entry(ctx, subscript_export_main);
    if (subscript_rt_ctx_trap_kind(ctx) != 0) {
        subscript_rt_ctx_release(ctx);
        return 3;
    }
    printf("%llu %llu %llu\n",
        (unsigned long long)subscript_rt_ctx_live_allocations(ctx),
        (unsigned long long)subscript_rt_ctx_live_bytes(ctx),
        (unsigned long long)subscript_rt_ctx_reserved_bytes(ctx));
    subscript_rt_ctx_release(ctx);
    return 0;
}
"#,
        &crate::emit_c_without_main(&check_program(&program).unwrap())
            .unwrap()
            .host_header,
    )
    .unwrap();
    let run = run_c_aot_with_entry(&program, &entry);
    assert!(
        run.status.success(),
        "ship accounting host exited with {}: {}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    let values: Vec<u64> = String::from_utf8(run.stdout)
        .expect("ship accounting output is UTF-8")
        .split_whitespace()
        .map(|value| value.parse().expect("ship accounting integer"))
        .collect();
    assert_eq!(values.len(), 3);
    let ship = (values[0], values[1], values[2]);

    assert_eq!(dev.0, 2, "three allocations minus one delete");
    assert_eq!(ship.0, dev.0, "tiers disagree on live allocation count");
    assert_ne!(ship.1, dev.1, "live bytes unexpectedly agree across tiers");
    assert_ne!(
        ship.2, dev.2,
        "reserved bytes unexpectedly agree across tiers"
    );
    eprintln!(
        "host memory accounting: dev=({}, {}, {}), ship=({}, {}, {})",
        dev.0, dev.1, dev.2, ship.0, ship.1, ship.2
    );
}

#[test]
fn collect_drops_dead_lir_temporaries_on_both_tiers() {
    let program = sources(
        "const COUNT: i32 = 20000;\n\
             let round: i32 = 0;\n\
             let state: i32 = 0x12345678;\n\
             let checksum: i32 = 0;\n\
             class Node {\n\
               value: i32; s9: string; s41: string; s105: string; s233: string;\n\
               next: Node | null;\n\
               constructor(value: i32, s9: string, s41: string, s105: string,\n\
                           s233: string, next: Node | null) {\n\
                 this.value = value; this.s9 = s9; this.s41 = s41;\n\
                 this.s105 = s105; this.s233 = s233; this.next = next;\n\
               }\n\
             }\n\
             export function main(): void {\n\
               if (round < 6) {\n\
                 let keep: Node | null = null;\n\
                 let dropped: Node | null = null;\n\
                 let suffix: string = \"\";\n\
                 let s9: string = \"\"; let s41: string = \"\";\n\
                 let s105: string = \"\"; let s233: string = \"\";\n\
                 for (let i: i32 = 0; i < COUNT; i += 1) {\n\
                   state = state * 1664525 + 1013904223;\n\
                   const uid: i32 = round * COUNT + i;\n\
                   suffix = `${uid}`;\n\
                   s9 = suffix.padStart(9, \"a\");\n\
                   s41 = suffix.padStart(41, \"b\");\n\
                   s105 = suffix.padStart(105, \"c\");\n\
                   s233 = suffix.padStart(233, \"d\");\n\
                   if ((state & 3) !== 0) {\n\
                     keep = new Node(state, s9, s41, s105, s233, keep);\n\
                   } else {\n\
                     dropped = new Node(state, s9, s41, s105, s233, dropped);\n\
                   }\n\
                 }\n\
                 dropped = null; suffix = \"\"; s9 = \"\"; s41 = \"\";\n\
                 s105 = \"\"; s233 = \"\";\n\
                 Context.collect();\n\
                 let cursor: Node | null = keep;\n\
                 while (cursor !== null) {\n\
                   checksum = checksum * 31 + cursor.value;\n\
                   checksum += cursor.s9.length + cursor.s41.length;\n\
                   checksum += cursor.s105.length + cursor.s233.length;\n\
                   cursor = cursor.next;\n\
                 }\n\
                 round += 1;\n\
               } else {\n\
                 Context.collect();\n\
               }\n\
             }\n",
    );
    let expected = vec![75_005, 75_005, 75_005, 75_005, 75_005, 75_005, 5];
    let dev = crate::jit::live_allocations_after_main_calls(&program, expected.len())
        .expect("dev collect allocation probe");

    let entry = host_entry(
        r#"
#include <stdio.h>

static void call_entry(subscript_rt_context* ctx, subscript_main_entry entry) {
    subscript_rt_ctx_enter_script(ctx);
    entry(ctx);
    subscript_rt_ctx_exit_script(ctx);
}

int main(void) {
    subscript_rt_context* ctx = subscript_rt_ctx_new();
    if (ctx == NULL) return 2;
    call_entry(ctx, subscript_init);
    for (int i = 0; i < 7; i++) {
        call_entry(ctx, subscript_export_main);
        if (subscript_rt_ctx_trap_kind(ctx) != 0) {
            subscript_rt_ctx_release(ctx);
            return 3;
        }
        printf("%llu%c",
            (unsigned long long)subscript_rt_ctx_live_allocations(ctx),
            i == 6 ? '\n' : ' ');
    }
    subscript_rt_ctx_release(ctx);
    return 0;
}
"#,
        &crate::emit_c_without_main(&check_program(&program).unwrap())
            .unwrap()
            .host_header,
    )
    .unwrap();
    let run = run_c_aot_with_entry(&program, &entry);
    assert!(
        run.status.success(),
        "ship collect host exited with {}: {}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    let ship = String::from_utf8(run.stdout)
        .expect("ship counts are UTF-8")
        .split_whitespace()
        .map(|value| value.parse::<u64>().expect("ship count is an integer"))
        .collect::<Vec<_>>();
    assert_eq!(dev, expected, "dev live allocation counts changed");
    assert_eq!(ship, expected, "ship live allocation counts changed");
    eprintln!("collect live allocations: dev={dev:?}, ship={ship:?}");
}

#[test]
fn host_allocation_attribution_reports_known_sites_on_both_tiers() {
    let program = sources(
        "class Cell {\n\
               value: i32;\n\
               constructor(value: i32) { this.value = value; }\n\
             }\n\
             export function main(): void {\n\
               const cell: Cell = new Cell(7);\n\
               const values: i32[] = [];\n\
               values.push(cell.value);\n\
             }\n",
    );
    let (dev, dev_positions) =
        crate::jit::allocation_attribution_after_run(&program).expect("dev attribution");

    let entry = host_entry(
        r#"
#include "allocation-metadata.h"
#include <stdio.h>
#include <string.h>

struct triple {
    uint32_t class_id;
    uint32_t pos_id;
    uint64_t bytes;
};

struct observed {
    struct triple triples[8];
    uint64_t count;
};

static void visit(
    void* userdata, uint32_t class_id, uint32_t pos_id,
    uint64_t payload_bytes) {
    struct observed* observed = (struct observed*)userdata;
    if (observed->count < 8) {
        struct triple* triple = &observed->triples[observed->count];
        triple->class_id = class_id;
        triple->pos_id = pos_id;
        triple->bytes = payload_bytes;
    }
    observed->count += 1;
}

static const char* class_name(uint32_t class_id) {
    for (uint64_t i = 0; i < subscript_alloc_class_count; ++i) {
        if (subscript_alloc_classes[i].class_id == class_id) {
            return subscript_alloc_classes[i].name;
        }
    }
    return NULL;
}

static void call_entry(subscript_rt_context* ctx, subscript_main_entry entry) {
    subscript_rt_ctx_enter_script(ctx);
    entry(ctx);
    subscript_rt_ctx_exit_script(ctx);
}

int main(void) {
    subscript_rt_context* ctx = subscript_rt_ctx_new();
    if (ctx == NULL) return 2;
    call_entry(ctx, subscript_init);
    if (subscript_rt_ctx_trap_kind(ctx) == 0) call_entry(ctx, subscript_export_main);
    if (subscript_rt_ctx_trap_kind(ctx) != 0) {
        subscript_rt_ctx_release(ctx);
        return 3;
    }

    struct observed observed = {0};
    uint64_t visited =
        subscript_rt_ctx_visit_live_allocations(ctx, visit, &observed);
    if (visited != 3 || observed.count != 3 ||
        subscript_rt_ctx_live_allocations(ctx) != 3) {
        subscript_rt_ctx_release(ctx);
        return 4;
    }

    for (uint64_t i = 0; i < observed.count; ++i) {
        const struct triple* triple = &observed.triples[i];
        if (triple->pos_id >= subscript_alloc_position_count) {
            subscript_rt_ctx_release(ctx);
            return 5;
        }
        const char* name = class_name(triple->class_id);
        const subscript_alloc_position_info* pos =
            &subscript_alloc_positions[triple->pos_id];
        uint32_t expected_line = 0;
        if (triple->class_id == 1 && name != NULL &&
            strcmp(name, "Cell") == 0) {
            expected_line = 6;
        } else if (triple->class_id == 4294967042u && name != NULL &&
                   strcmp(name, "Array") == 0) {
            expected_line = 7;
        } else if (triple->class_id == 4294967043u && name != NULL &&
                   strcmp(name, "ArrayData") == 0) {
            expected_line = 8;
        } else {
            subscript_rt_ctx_release(ctx);
            return 6;
        }
        if (strcmp(pos->file, "test.ts") != 0 ||
            pos->line != expected_line) {
            subscript_rt_ctx_release(ctx);
            return 7;
        }
        printf("%u %u %llu\n", triple->class_id, triple->pos_id,
               (unsigned long long)triple->bytes);
    }
    subscript_rt_ctx_release(ctx);
    return 0;
}
"#,
        &crate::emit_c_without_main(&check_program(&program).unwrap())
            .unwrap()
            .host_header,
    )
    .unwrap();
    let run = run_c_aot_with_entry(&program, &entry);
    assert!(
        run.status.success(),
        "ship attribution host exited with {}: {}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    let values: Vec<u64> = String::from_utf8(run.stdout)
        .expect("ship attribution output is UTF-8")
        .split_whitespace()
        .map(|value| value.parse().expect("ship attribution integer"))
        .collect();
    assert_eq!(values.len(), 9);
    let mut ship: Vec<(u32, u32, u64)> = values
        .chunks_exact(3)
        .map(|v| (v[0] as u32, v[1] as u32, v[2]))
        .collect();
    ship.sort_unstable();

    // §112 rule 1 reserves id 0 on each tier, so the first script
    // site of each table is id 1. LIR ids place class members before
    // free functions, so the constructor's lifetime-check position
    // takes dev slot 1 before `main` contributes its allocation
    // positions. The source-resolution assertion below pins the
    // semantic sites behind these local ids.
    assert_eq!(
        dev,
        vec![(1, 2, 4), (0xFFFF_FF02, 3, 40), (0xFFFF_FF03, 6, 16),],
        "dev attribution triples changed"
    );
    assert_eq!(
        ship,
        vec![(1, 1, 16), (0xFFFF_FF02, 2, 48), (0xFFFF_FF03, 3, 16),],
        "ship attribution triples changed"
    );
    let dev_sites: Vec<(u32, &str, u32)> = dev
        .iter()
        .map(|&(class_id, pos_id, _)| {
            let pos = dev_positions
                .get(pos_id)
                .expect("the dev table holds every recorded id");
            (class_id, pos.file.as_str(), pos.line)
        })
        .collect();
    assert_eq!(
        dev_sites,
        vec![
            (1, "test.ts", 6),
            (0xFFFF_FF02, "test.ts", 7),
            (0xFFFF_FF03, "test.ts", 8),
        ],
        "dev position table did not resolve the known sites"
    );
    eprintln!("allocation attribution: dev={dev:?}, ship={ship:?}");
}

#[test]
fn allocation_corpus_object_request_counts_match_across_tiers() {
    let cases = [
        (
            "t26-allocation-failure-new",
            include_str!("../../corpus/trap/t26-allocation-failure-new.ts"),
            3,
        ),
        (
            "t28-allocation-failure-array-literal",
            include_str!("../../corpus/trap/t28-allocation-failure-array-literal.ts"),
            4,
        ),
        (
            "t29-allocation-failure-push-grow",
            include_str!("../../corpus/trap/t29-allocation-failure-push-grow.ts"),
            4,
        ),
        (
            "t30-allocation-failure-string-concat",
            include_str!("../../corpus/trap/t30-allocation-failure-string-concat.ts"),
            4,
        ),
        (
            "t31-allocation-failure-template",
            include_str!("../../corpus/trap/t31-allocation-failure-template.ts"),
            3,
        ),
        (
            "t32-allocation-failure-generator-frame",
            include_str!("../../corpus/trap/t32-allocation-failure-generator-frame.ts"),
            2,
        ),
        (
            "t33-allocation-failure-json-raw-new",
            include_str!("../../corpus/trap/t33-allocation-failure-json-raw-new.ts"),
            5,
        ),
    ];

    for (id, source, expected) in cases {
        let files = vec![SourceFile::new(format!("{id}.ts"), source)];
        let entry = host_entry(
            r#"
#include <stdio.h>

static void call_entry(subscript_rt_context* ctx, subscript_main_entry entry) {
    subscript_rt_ctx_enter_script(ctx);
    entry(ctx);
    subscript_rt_ctx_exit_script(ctx);
}

int main(void) {
    subscript_rt_context* ctx = subscript_rt_ctx_new();
    if (ctx == NULL) return 2;
    call_entry(ctx, subscript_init);
    if (subscript_rt_ctx_trap_kind(ctx) == 0) call_entry(ctx, subscript_export_main);
    if (subscript_rt_ctx_trap_kind(ctx) != 0) {
        subscript_rt_ctx_release(ctx);
        return 3;
    }
    printf("%llu\n",
        (unsigned long long)subscript_rt_ctx_live_allocations(ctx));
    subscript_rt_ctx_release(ctx);
    return 0;
}
"#,
            &crate::emit_c_without_main(&check_program(&files).unwrap())
                .unwrap()
                .host_header,
        )
        .unwrap();
        let dev = crate::jit::memory_accounting_after_run(&files)
            .expect("dev allocation count")
            .0;
        let run = run_c_aot_with_entry(&files, &entry);
        assert!(
            run.status.success(),
            "{id}: ship allocation-count host exited with {}: {}",
            run.status,
            String::from_utf8_lossy(&run.stderr)
        );
        let ship: u64 = String::from_utf8(run.stdout)
            .expect("ship count output is UTF-8")
            .trim()
            .parse()
            .expect("ship allocation count");
        eprintln!("{id}: live object allocations dev={dev}, ship={ship}");
        assert_eq!(dev, expected, "{id}: dev exact allocation count changed");
        assert_eq!(ship, expected, "{id}: ship exact allocation count changed");
    }
}

#[test]
fn the_runtime_staticlib_resolves_to_a_file() {
    let path = runtime_staticlib_path().expect("runtime static library");
    assert!(path.is_file(), "{} must exist", path.display());
}

#[test]
fn trap_line_parsing_is_total() {
    let table = PositionTable::new();
    assert!(parse_trap(b"", &table, b"").is_none());
    assert!(parse_trap(b"something else\n", &table, b"").is_none());
    assert!(parse_trap(b"trap 999 0 unknown\n", &table, b"").is_none());
    let r = parse_trap(b"trap 2 0 pop() on an empty array\n", &table, b"before\n").expect("parsed");
    assert_eq!(r.rule, TrapKind::EmptyPop);
    // §112 rule 1: id 0 is the reserved entry of the table this
    // program carries.
    assert_eq!(r.pos, crate::position_table::no_script_site());
    assert!(r.message.contains("empty"));
    assert_eq!(r.stdout, b"before\n");
}

/// The archive freshness reads cargo's dep-info: a newer file that the
/// dep-info does not list leaves the archive fresh; a newer listed source,
/// a newer manifest, a newer lockfile, a missing lockfile, and a missing
/// dep-info make it stale.
///
/// Cost: under 10 ms. The test writes six small files and sets their
/// modification times.
#[test]
fn staticlib_freshness_reads_the_dep_info() {
    use std::time::{Duration, SystemTime};
    let dir = TempDir::new("freshness").expect("temp dir");
    let root = dir.path.clone();
    let set = |name: &str, seconds: u64| {
        let path = root.join(name);
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .expect("open file");
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
            .expect("set modification time");
        path
    };
    let source = set("listed source.rs", 100);
    set("Cargo.toml", 100);
    let lockfile = set("Cargo.lock", 100);
    let archive = set("libsubscript_runtime.a", 200);
    let dep_info = archive.with_extension("d");
    std::fs::write(
        &dep_info,
        format!(
            "{}: {}\n",
            archive.display(),
            source.display().to_string().replace(' ', "\\ ")
        ),
    )
    .expect("write dep-info");
    set("tests.rs", 300);
    assert!(
        staticlib_is_fresh(&archive, &root, &lockfile),
        "an unlisted newer file leaves the archive fresh"
    );

    set("listed source.rs", 300);
    assert!(
        !staticlib_is_fresh(&archive, &root, &lockfile),
        "a newer listed source makes the archive stale"
    );
    set("listed source.rs", 100);
    set("Cargo.toml", 300);
    assert!(
        !staticlib_is_fresh(&archive, &root, &lockfile),
        "a newer manifest makes the archive stale"
    );
    set("Cargo.toml", 100);
    set("Cargo.lock", 300);
    assert!(
        !staticlib_is_fresh(&archive, &root, &lockfile),
        "a newer lockfile makes the archive stale"
    );
    set("Cargo.lock", 100);
    assert!(
        staticlib_is_fresh(&archive, &root, &lockfile),
        "an older lockfile leaves the archive fresh"
    );

    std::fs::remove_file(&lockfile).expect("remove lockfile");
    assert!(
        !staticlib_is_fresh(&archive, &root, &lockfile),
        "a missing lockfile makes the archive stale"
    );
    set("Cargo.lock", 100);
    assert!(
        staticlib_is_fresh(&archive, &root, &lockfile),
        "the control is fresh again"
    );

    std::fs::remove_file(&dep_info).expect("remove dep-info");
    assert!(
        !staticlib_is_fresh(&archive, &root, &lockfile),
        "a missing dep-info makes the archive stale"
    );
}

/// The runtime build runs in the runtime directory, so `rustup` selects
/// the pinned toolchain from any working directory of the caller. It
/// passes `--target-dir`, so `cargo` writes the file that the step reads.
///
/// Cost: under 1 ms. The test builds the command and does not run it.
#[test]
fn runtime_build_command_runs_in_the_runtime_directory() {
    let runtime_dir = Path::new("workspace/runtime");
    let target_dir = Path::new("workspace/target");
    let command = runtime_build_command(runtime_dir, target_dir, false);
    assert_eq!(command.get_current_dir(), Some(runtime_dir));
    let args: Vec<_> = command.get_args().collect();
    let flag = args
        .iter()
        .position(|arg| *arg == "--target-dir")
        .expect("the command passes --target-dir");
    assert_eq!(args.get(flag + 1), Some(&target_dir.as_os_str()));
}

/// A `Cargo.lock` newer than an old archive gives stale. The step that
/// follows a successful build gives fresh, and it keeps the archive bytes.
/// A source newer than the time that the step takes stays stale. The
/// first assertion is the control without the step.
///
/// Cost: under 10 ms. The test writes five small files and sets their
/// modification times.
#[test]
fn marking_the_archive_current_makes_it_fresh_after_a_newer_lockfile() {
    use std::time::{Duration, SystemTime};
    let dir = TempDir::new("archive-mark").expect("temp dir");
    let root = dir.path.clone();
    let set = |name: &str, contents: &[u8], seconds: u64| {
        let path = root.join(name);
        std::fs::write(&path, contents).expect("write file");
        std::fs::File::options()
            .write(true)
            .open(&path)
            .expect("open file")
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
            .expect("set modification time");
        path
    };
    let source = set("source.rs", b"", 100);
    set("Cargo.toml", b"", 100);
    let archive = set("libsubscript_runtime.a", b"archive bytes", 200);
    let lockfile = set("Cargo.lock", b"", 300);
    std::fs::write(
        archive.with_extension("d"),
        format!("{}: {}\n", archive.display(), source.display()),
    )
    .expect("write dep-info");

    assert!(
        !staticlib_is_fresh(&archive, &root, &lockfile),
        "with no step, a newer lockfile makes the archive stale"
    );
    let started = SystemTime::UNIX_EPOCH + Duration::from_secs(400);
    mark_archive_current(&archive, started).expect("mark the archive");
    assert!(
        staticlib_is_fresh(&archive, &root, &lockfile),
        "the step makes the archive fresh"
    );
    assert_eq!(
        std::fs::read(&archive).expect("read archive"),
        b"archive bytes"
    );

    set("source.rs", b"", 500);
    mark_archive_current(&archive, started).expect("mark the archive");
    assert!(
        !staticlib_is_fresh(&archive, &root, &lockfile),
        "a source that changed during the build stays newer than the archive"
    );
}

#[test]
fn aot_missing_main_preserves_diagnostic_details() {
    let error =
        run_c_aot(&sources("export function tick(): void {}")).expect_err("runner requires main");
    eprintln!("run_c_aot: {error}");
    assert!(matches!(&error, RunError::Rejected(_)), "{error:?}");
    assert!(error.to_string().contains("= rule:"));
}

/// One build, two runs: the second run adds an environment variable, and
/// each run gives the stdout of the program. A run with accounting is
/// refused before the build. Cost: one C compile and link, two runs.
#[test]
fn configured_runs_build_once_and_run_each_entry() {
    let files = [SourceFile::new(
        "main.ts",
        "export function main(): void { print(`a`); }",
    )];
    let variables: &[(&str, &str)] = &[("SUBSCRIPT_SHIP_TEST_VARIABLE", "1")];
    let results =
        run_c_aot_configured_runs(&files, RunConfig::default(), &[&[], variables]).expect("builds");
    assert_eq!(results.len(), 2);
    for result in results {
        assert_eq!(result.expect("runs").stdout, b"a\n");
    }
    let config = RunConfig {
        memory_accounting: true,
        ..RunConfig::default()
    };
    assert!(matches!(
        run_c_aot_configured_runs(&files, config, &[&[]]),
        Err(RunError::Internal(_))
    ));
}

/// Cost: measured wall time 0.05 s on the development host.
/// Results are not retained; collection is off, so their blocks remain live.
#[test]
fn s421_dev_counts() {
    let files = sources(include_str!("../tests/support/string_expression.ts"));
    let config = crate::RunConfig {
        collection: Some((subscript_runtime::context::CollectionMode::Off, 0)),
        ..Default::default()
    };
    let mut dev = crate::ReloadSession::new_configured(&files, config).unwrap();
    for row in 0..9 {
        let before = dev.live_allocations();
        for _ in 0..1_000 {
            dev.call_export(&format!("form{row}")).unwrap();
        }
        let count = dev.live_allocations() - before;
        eprintln!("dev form{row}: {count}");
        assert_eq!(
            count,
            match row {
                6 => 3_000,
                7 => 0,
                _ => 1_000,
            },
            "form{row}"
        );
    }
}

/// Cost: measured wall time 0.45 s on the development host.
/// Results are not retained; collection is off, so their blocks remain live.
#[test]
fn s421_ship_counts() {
    let files = sources(include_str!("../tests/support/string_expression.ts"));
    let emitted = crate::emit_c_without_main(&check_program(&files).unwrap()).unwrap();
    let mut body = String::new();
    for row in 0..9 {
        body.push_str(&format!("{{ uint64_t before=subscript_rt_ctx_live_allocations(ctx); for(int i=0;i<1000;i++) subscript_export_form{row}(ctx); printf(\"%llu\\n\",(unsigned long long)(subscript_rt_ctx_live_allocations(ctx)-before)); }}\n"));
    }
    let entry = host_entry(
        r#"
#include <stdio.h>
int main(void) {
    subscript_rt_context* ctx=subscript_rt_ctx_new();
    subscript_rt_ctx_set_collection(ctx,0,0);
    subscript_rt_ctx_enter_script(ctx);
    subscript_init(ctx);
    ROWS
    subscript_rt_ctx_exit_script(ctx);
    subscript_rt_ctx_release(ctx);
    return 0;
}
"#,
        &emitted.host_header,
    )
    .unwrap()
    .replace("ROWS", &body);
    let run = run_c_aot_with_entry(&files, &entry);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let counts: Vec<usize> = String::from_utf8(run.stdout)
        .unwrap()
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    eprintln!("ship: {counts:?}");
    assert_eq!(counts, [1000, 1000, 1000, 1000, 1000, 1000, 3000, 0, 1000]);
}

/// Cost: measured wall time under 0.6 s on the development host.
/// Collection is off. Free releases each owned block; controls retain their blocks.
#[test]
fn s423_dev_counts() {
    let files = sources(include_str!("../tests/support/free_closure_regex.ts"));
    let config = crate::RunConfig {
        collection: Some((subscript_runtime::context::CollectionMode::Off, 0)),
        ..Default::default()
    };
    let mut dev = crate::ReloadSession::new_configured(&files, config).unwrap();
    for row in 0..7 {
        let before = dev.live_allocations();
        for _ in 0..1_000 {
            dev.call_export(&format!("form{row}")).unwrap();
        }
        let count = dev.live_allocations() - before;
        eprintln!("dev form{row}: {count}");
        assert_eq!(count, [0, 1000, 0, 3000, 0, 1000, 0][row], "form{row}");
    }
}

/// Cost: measured wall time under 0.6 s on the development host.
/// Collection is off. Free releases each owned block; controls retain their blocks.
#[test]
fn s423_ship_counts() {
    let files = sources(include_str!("../tests/support/free_closure_regex.ts"));
    let emitted = crate::emit_c_without_main(&check_program(&files).unwrap()).unwrap();
    let mut body = String::new();
    for row in 0..7 {
        body.push_str(&format!("{{ uint64_t before=subscript_rt_ctx_live_allocations(ctx); for(int i=0;i<1000;i++) subscript_export_form{row}(ctx); printf(\"%llu\\n\",(unsigned long long)(subscript_rt_ctx_live_allocations(ctx)-before)); }}\n"));
    }
    let entry = host_entry(
        r#"
#include <stdio.h>
int main(void) {
    subscript_rt_context* ctx=subscript_rt_ctx_new();
    subscript_rt_ctx_set_collection(ctx,0,0);
    subscript_rt_ctx_enter_script(ctx);
    subscript_init(ctx);
    ROWS
    subscript_rt_ctx_exit_script(ctx);
    subscript_rt_ctx_release(ctx);
    return 0;
}
"#,
        &emitted.host_header,
    )
    .unwrap()
    .replace("ROWS", &body);
    let run = run_c_aot_with_entry(&files, &entry);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let counts: Vec<usize> = String::from_utf8(run.stdout)
        .unwrap()
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    eprintln!("ship: {counts:?}");
    assert_eq!(counts, [0, 1000, 0, 3000, 0, 1000, 0]);
}

/// Free restores the requested-byte allowance before each poll.
/// Cost: measured wall time under 0.6 s on the development host.
#[test]
fn s423_free_restores_collection_headroom() {
    let files = sources(include_str!("../tests/support/free_closure_regex.ts"));
    let config = crate::RunConfig {
        collection: Some((subscript_runtime::context::CollectionMode::Automatic, 256)),
        ..Default::default()
    };
    let mut dev = crate::ReloadSession::new_configured(&files, config).unwrap();
    let before = dev.collection_stats().automatic_collections;
    dev.call_export("churn").unwrap();
    assert_eq!(dev.collection_stats().automatic_collections, before);
    dev.call_export("control").unwrap();
    assert!(dev.collection_stats().automatic_collections > before);
}

/// §437 rule 3. Cost: two ship builds and 100,000 conversions per alias after one literal warmup.
#[test]
fn nullable_alias_ship_allocation_count() {
    for alias in ["\"x\"|\"y\"", "CEnum<{x:3;y:7}>"] {
        let source = format!("type A={alias}; function pick(b:boolean):A|null {{return b?null:\"y\";}} function text(v:A|null):string|null {{return v;}} export function step():void {{const a=text(pick(true)); const b=text(pick(false));}} export function main():void {{}}");
        let files = sources(&source);
        let emitted = crate::emit_c_without_main(&check_program(&files).unwrap()).unwrap();
        let entry = host_entry(
            r#"
#include <stdio.h>
int main(void) {
    subscript_rt_context* ctx=subscript_rt_ctx_new();
    subscript_rt_ctx_set_collection(ctx,0,0);
    subscript_rt_ctx_enter_script(ctx);
    subscript_init(ctx);
    subscript_export_step(ctx);
    uint64_t before=subscript_rt_ctx_live_allocations(ctx);
    for(int i=0;i<50000;i++) subscript_export_step(ctx);
    printf("%llu\n",(unsigned long long)(subscript_rt_ctx_live_allocations(ctx)-before));
    subscript_rt_ctx_exit_script(ctx);
    subscript_rt_ctx_release(ctx);
    return 0;
}
"#,
            &emitted.host_header,
        )
        .unwrap();
        let run = run_c_aot_with_entry(&files, &entry);
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(run.stdout, b"0\n", "{alias}");
    }
}
