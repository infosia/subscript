thread_local! {
    pub(super) static COPY_CHAIN_STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
use crate::{check_program, SourceFile};
// compiler.md §398 rule 3a: count work-list steps for 500 and 1,000 copies.
// Cost: two checker calls; no native build.
#[test]
fn copy_chain_cost() {
    fn measure(count: usize) -> usize {
        let mut source = String::from("class N { v: i32 = 1; } function mk(): N | null { return new N(); } export function main(): void {\n");
        for i in 0..count {
            source.push_str(&format!("let a{i}: N | null = null;\n"));
        }
        source.push_str("let i = 0; while (i < 3) {\n");
        for i in 0..count - 1 {
            source.push_str(&format!("a{i} = a{};\n", i + 1));
        }
        source.push_str(&format!("a{} = mk(); i++; }} }}", count - 1));
        COPY_CHAIN_STEPS.with(|steps| steps.set(0));
        assert!(check_program(&[SourceFile::new("main.ts", source)]).is_ok());
        COPY_CHAIN_STEPS.with(|steps| steps.get())
    }
    let small = measure(500);
    let large = measure(1000);
    eprintln!("copy chain: 500={small:?}, 1000={large:?}");
    assert!(
        small > 0 && large * 10 <= small * 22,
        "500={small:?}, 1000={large:?}"
    );
}
