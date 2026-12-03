use subscript_compiler::{check_program, RuleCode, SourceFile};

// compiler.md §388 rules 1 to 4. Cost: short checker runs; no external processes.
#[test]
fn handle_array_await_controls() {
    // one: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const hs = [job(1)]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // one: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const hs = job(1); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        let errors = result.expect_err("a dropped handle keeps S013");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{errors:?}"
        );
    }
    // two: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const hs = [job(1), job(2)]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // two: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const hs = [job(1), job(2)]; job(3); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        let errors = result.expect_err("a dropped handle keeps S013");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{errors:?}"
        );
    }
    // statement: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { [job(1)]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // statement: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { job(1); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        let errors = result.expect_err("a dropped handle keeps S013");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{errors:?}"
        );
    }
    // two_statement: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { [job(1), job(2)]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // two_statement: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { job(1); job(2); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        let errors = result.expect_err("a dropped handle keeps S013");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{errors:?}"
        );
    }
    // handle: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { await job(1); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // handle: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { job(1); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        let errors = result.expect_err("a dropped handle keeps S013");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{errors:?}"
        );
    }
    // nested: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const hs = [job(1)]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // nested: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const hs = [[job(1)]]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        let errors = result.expect_err("a dropped handle keeps S013");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{errors:?}"
        );
    }
    // pushed: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { pushed(); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // pushed: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { await Promise.all(pushed()); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // literal: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { literal(); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // literal: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { await Promise.all(literal()); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // mapped: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { mapped(); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // mapped: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { await Promise.all(mapped()); }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // ternary: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const p = job(1); const q = job(2); const hs = c ? [p] : [q]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        let errors = result.expect_err("a dropped handle keeps S013");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{errors:?}"
        );
    }
    // ternary: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const p = job(1); const q = job(2); const hs = c ? [p,q] : [p,q]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // nullish: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
class Box { xs: Promise<i32>[] = []; }
async function f(c: boolean, box: Box | null): Promise<void> { const p = job(1); const q = job(2); const holder = new Box(); holder.xs = [p]; const hs = (c ? box : holder)?.xs ?? [p,q]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        let errors = result.expect_err("a dropped handle keeps S013");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{errors:?}"
        );
    }
    // nullish: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
class Box { xs: Promise<i32>[] = []; }
async function f(c: boolean, box: Box | null): Promise<void> { const p = job(1); const q = job(2); const holder = new Box(); holder.xs = [p,q]; const hs = (c ? box : holder)?.xs ?? [p,q]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // and: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const p = job(1); const q = job(2); ([p].length > 0) && [p,q]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        let errors = result.expect_err("a dropped handle keeps S013");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{errors:?}"
        );
    }
    // and: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const p = job(1); const q = job(2); ([p,q].length > 0) && [p,q]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // or: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const p = job(1); const q = job(2); ([p].length > 0) || [p,q]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        let errors = result.expect_err("a dropped handle keeps S013");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{errors:?}"
        );
    }
    // or: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const p = job(1); const q = job(2); ([p,q].length > 0) || [p,q]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // lambda_control: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const fs = [(): void => { const a = [job(1)]; }]; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    // lambda_control: tsc 5.9.2 accepts.
    {
        let source = r#"async function job(n: i32): Promise<i32> { return n; }
function pushed(): Promise<i32>[] { const hs: Promise<i32>[] = []; hs.push(job(1)); return hs; }
function literal(): Promise<i32>[] { return [job(1)]; }
function mapped(): Promise<i32>[] { return [1].map(job); }
async function f(c: boolean): Promise<void> { const f = (): void => { const a = [job(1)]; }; }
"#;
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
}
