//! compiler.md §390 rules 4 and 5: the environment keeps the receiver.
//! Cost: two checker calls, three tiers, one C build; measured 0.61 s.
use super::counted_measurement_tests::outcome_with_output_in_three_tiers;
const PROGRAM: &str = r#"class H {
  n:i32=42;
  keep(f:()=>i32=():i32=>this.n):()=>i32 { return f; }
}
function make():()=>i32 { const h=new H(); return h.keep(); }
export async function main():Promise<void> {
  const f=make();
  for(let i:i32=0;i<200;i++) { const h=new H(); h.n=i; }
  Context.collect();
  for(let i:i32=0;i<200;i++) { const h=new H(); h.n=i; }
  print(`${f()}`);
}"#;
#[test]
fn default_keeps_receiver_in_three_tiers() {
    outcome_with_output_in_three_tiers("default-lambda-this", PROGRAM, 0, false, Some(b"42\n"));
}
