//! Called lambdas in the three tiers (compiler.md §387): both group orders,
//! both branches, three-member chains, nested lambdas, a value receiver,
//! field stores, collection, exceptions, recursion, generators, async loops,
//! and a string parameter retained across suspension.
//! Cost: two checker calls, one interpreter run, one reload session,
//! and one C build; measured 0.78 s.
use super::counted_measurement_tests::outcome_with_output_in_three_tiers;
const PROGRAM: &str = r#"class Box { v:i32; constructor(v:i32){this.v=v;} }
@ValueType class V3 { x:i32=0; }
function churn():void {for(let i:i32=0;i<200;i++){const t=new Box(i);}}
// compiler.md §387 rules 3 and 13: each group forwards the original address.
@ValueType
class CalledReceiver {
  n: i32 = 0;
  run(): void {
    const a = (): void => { b(); };
    const b = (): void => { this.n++; };
    a();
    const d = (): void => { this.n++; };
    const c = (): void => { d(); };
    c();
  }
}
function calledGroups(): void {
  let n: i32 = 0;
  { const a=():void=>{b();}; const b=():void=>{n++;}; a(); }
  { const b=():void=>{n++;}; const a=():void=>{b();}; a(); }
  for (const flag of [true, false]) {
    if (flag) {
      { const a=():void=>{b();}; const b=():void=>{n++;}; a(); }
      { const b=():void=>{n++;}; const a=():void=>{b();}; a(); }
    }
    else {
      { const a=():void=>{b();}; const b=():void=>{n++;}; a(); }
      { const b=():void=>{n++;}; const a=():void=>{b();}; a(); }
    }
  }
  { const a=():void=>{b();}; const b=():void=>{c();}; const c=():void=>{n++;}; a(); }
  { const c=():void=>{n++;}; const b=():void=>{c();}; const a=():void=>{b();}; a(); }
  (():void=>{const a=():void=>{b();}; const b=():void=>{n++;}; a();})();
  const nested=():void=>{const a=():void=>{b();}; const b=():void=>{n++;}; a();};
  nested();
  print(`groups ${n}`);
  const r=new CalledReceiver(); r.run(); print(`called receiver ${r.n}`);
  const v=new V3(); const field=():void=>{v.x++;}; field(); field(); print(`called field ${v.x}`);
  let box:Box=new Box(0); const store=():void=>{box=new Box(box.v+1);};
  store(); churn(); Context.collect(); store(); print(`called collect ${box.v}`);
  const throwing=():void=>{n++; throw new Error("called");};
  try {throwing();} catch(e) {print(`called catch ${n}`);}
  const recurse=(k:i32):void=>{n++; if(k>0){recurse(k-1);}};
  recurse(2); print(`called recursion ${n}`);
}
function* calledGenerator(): Generator<i32> {
  let n:i32=0; const bumpValue=():i32=>{n++; return n;}; yield bumpValue(); yield bumpValue();
}
async function calledAsync(): Promise<i32> {
  let n:i32=0; const bump=():void=>{n++;}; bump(); await Context.suspend(); bump(); return n;
}
function* ids(prefix:string):Generator<string> {
 let next:i32=0;const fresh=():string=>{next++;return `${prefix}${next}`;};
 yield fresh();yield fresh();
}
async function polls():Promise<i32> {
 let ticks:i32=0;const tick=():i32=>{ticks++;return ticks;};let last:i32=0;
 for(let i:i32=0;i<3;i++){await Context.suspend();last=tick();}return last;
}
export async function main(): Promise<void> {
  for(const id of ids("t")){print(id);}
  print(`${await polls()}`);
  calledGroups();
  for(const n of calledGenerator()){print(`called gen ${n}`);}
  print(`called async ${await calledAsync()}`);
}
"#;
const OUTPUT: &[u8] = b"t1\nt2\n3\ngroups 10\ncalled receiver 2\ncalled field 2\ncalled collect 2\ncalled catch 11\ncalled recursion 14\ncalled gen 1\ncalled gen 2\ncalled async 2\n";
#[test]
fn called_lambdas_agree_in_three_tiers() {
    outcome_with_output_in_three_tiers("called-lambda", PROGRAM, 0, false, Some(OUTPUT));
}

// compiler.md §399 rule 5. Cost: one interpreter run; measured 0.04 s.
#[test]
fn named_callback_writer_matches_golden() {
    use super::Interpreter;
    use subscript_compiler::{check_program, SourceFile};
    let files = [SourceFile::new(
        "named-callback-writers.ts",
        include_str!(
            "../../../corpus/accept/a545-a-called-lambda-passed-to-a-callback-built-in.ts"
        ),
    )];
    let hir = check_program(&files).expect("checked source");
    let module = crate::lir::lower_module(&hir).expect("verified LIR");
    let mut interpreter = Interpreter::new(&module).expect("interpreter");
    interpreter
        .script_call(|interpreter| {
            if let Some(initializer) = module.initializer {
                interpreter.call_function(initializer, Vec::new())?;
            }
            interpreter.call_function(module.entry.expect("entry"), Vec::new())
        })
        .expect("main");
    assert_eq!(
        interpreter.context.take_stdout(),
        include_bytes!(
            "../../../corpus/accept/a545-a-called-lambda-passed-to-a-callback-built-in.expected"
        )
    );
}
