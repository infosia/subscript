//! compiler.md §392 rules 1 to 5: one C build checks both task outcomes.
use std::path::PathBuf;
use subscript_codegen::{run_c_aot_configured, NativeLibrary, RunConfig, RunError};
use subscript_compiler::SourceFile;

#[test]
fn completed_ship_step_reports_failure() {
    let scratch =
        std::env::temp_dir().join(format!("subscript-step-failure-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("scratch");
    let hook = scratch.join("hook.c");
    std::fs::write(
        &hook,
        r#"
#include <stdio.h>
#include "program.h"
void setup(subscript_rt_context* ctx) {
    subscript_rt_ctx_set_collection(ctx, 0, 0);
}
void check(subscript_rt_context* ctx) {
    for (int observed = 1; observed >= 0; observed--) {
        subscript_rt_ctx_enter_script(ctx);
        if (observed) { subscript_export_observed(ctx); }
        else { subscript_export_lost(ctx); }
        subscript_rt_ctx_exit_script(ctx);
        int result, count = 0;
        do {
            result = subscript_rt_ctx_collect_step(ctx, 1);
            if (result == 1 && subscript_rt_ctx_trap_kind(ctx)) printf("early-trap\n");
            if (++count > 10000 || result < 0) { printf("bad-step\n"); return; }
        } while (result == 1);
        uint64_t len = 0;
        const uint8_t* message = subscript_rt_ctx_trap_message(ctx, &len);
        printf("%d %u %u %.*s\n", observed, subscript_rt_ctx_trap_kind(ctx),
            subscript_rt_ctx_trap_pos_id(ctx), (int)len, message);
    }
}
"#,
    )
    .expect("hook");
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    // SAFETY: the library supplies only host hooks.
    let libraries =
        [
            unsafe {
                NativeLibrary::new(vec![repo.join("runtime/include")], vec![hook], Vec::new())
            },
        ];
    let mut config = RunConfig::default().with_native_libraries(&libraries);
    config.pre_init_hook = Some("setup");
    config.post_run_hook = Some("check");
    let source = "async function fail(): Promise<void> { throw new Error(\"lost\"); }\nasync function observe(): Promise<void> { try { await fail(); } catch (e) {} }\nclass Holder { task: Promise<void>; constructor(task: Promise<void>) { this.task = task; } }\nexport function observed(): void { const h = new Holder(observe()); }\nexport function lost(): void { const h = new Holder(fail()); }\nexport function main(): void {}\n";
    let result = run_c_aot_configured(&[SourceFile::new("step.ts", source)], config);
    let _ = std::fs::remove_dir_all(scratch);
    let stdout = match result {
        Err(RunError::Trap(trap)) => {
            assert_eq!(trap.message, "Error: lost");
            assert_eq!((trap.pos.line, trap.pos.col), (1, 40));
            trap.stdout
        }
        Ok(_) => panic!("expected completed step trap"),
        Err(error) => panic!("ship run: {error:?}"),
    };
    let text = String::from_utf8(stdout).expect("text");
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[0].starts_with("1 0 0 "), "{text}");
    assert!(lines[1].starts_with("0 29 "), "{text}");
    assert!(lines[1].ends_with(" Error: lost"), "{text}");
    assert_ne!(lines[1].split_whitespace().nth(2), Some("0"), "{text}");
}
