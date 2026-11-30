#![cfg(debug_assertions)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

static GATE_LOCK: Mutex<()> = Mutex::new(());
const AUDIT_HASH: &str = "fedcba9876543210fedcba9876543210fedcba98";

struct Stubs {
    dir: PathBuf,
    records_before: BTreeSet<PathBuf>,
}

impl Stubs {
    fn new(case: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "subscript-gate-test-{}-{nonce}-{case}",
            std::process::id()
        ));
        std::fs::create_dir(&dir).unwrap();
        // compiler.md section 361 rule 2: each case makes its own database.
        std::fs::create_dir(dir.join("advisory-db")).unwrap();
        // compiler.md section 363 acceptance 4: no case reads the home
        // directory of the user.
        std::fs::create_dir(dir.join("cargo-home")).unwrap();
        if case == "audit-config" {
            std::fs::write(dir.join("cargo-home/audit.toml"), "[advisories]\n").unwrap();
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        // compiler.md section 363 rule 3: 90 days passes, 91 days fails.
        let commit_time = now - if case == "audit-stale" { 91 } else { 90 } * 86_400;
        let stubs = Self {
            dir,
            records_before: gate_records(),
        };
        stubs.write(
            "cargo",
            &format!(
                r#"#!/bin/sh
case "$1" in
    -V) echo 'cargo stub' ;;
    fmt) exit 0 ;;
    build)
        if [ '{case}' = warning ]; then echo 'warning: build warning' >&2; fi
        ;;
    test)
        if [ '{case}' = timeout ]; then exec sleep 3; fi
        if [ '{case}' = timeout-unenforced ]; then
            trap '' TERM
            sleep 3
        fi
        if [ '{case}' = sleep ]; then
            touch "$(dirname "$0")/test-started"
            sleep 20
        fi
        case "$*" in
            *--release*)
                [ "$SUBSCRIPT_FULL_INTERPRETER_SWEEP" = 1 ] || exit 90
                echo 'release sweep: 1'
                ;;
        esac
        if [ '{case}' = failed ]; then
            echo 'test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s'
            exit 1
        fi
        echo 'test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s'
        echo 'test result: ok. 3 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.00s'
        if [ '{case}' = skip ]; then echo 'gate-skip: stub_suite unset fixture variable'; fi
        ;;
    clippy)
        if [ '{case}' = clippy-compiler ]; then
            echo 'warning: `subscript-compiler` (lib) generated 8 warnings' >&2
        else
            echo 'warning: `subscript-compiler` (lib) generated 7 warnings' >&2
        fi
        if [ '{case}' = clippy-runtime ]; then
            echo 'warning: `subscript-runtime` (lib) generated 19 warnings' >&2
        else
            echo 'warning: `subscript-runtime` (lib) generated 18 warnings' >&2
        fi
        if [ '{case}' = clippy ]; then
            echo 'warning: `subscript-codegen` (lib) generated 14 warnings' >&2
        else
            echo 'warning: `subscript-codegen` (lib) generated 13 warnings' >&2
        fi
        echo 'warning: `subscript-codegen` (lib test) generated 99 warnings' >&2
        echo 'warning: `subscript-compiler` (test "fixture") generated 99 warnings' >&2
        echo 'warning: `another-crate` (lib) generated 99 warnings' >&2
        ;;
    audit)
        if [ "$2" = --version ]; then echo 'cargo-audit stub'; exit 0; fi
        echo 'audit stub ran'
        if [ '{case}' = audit-vulnerable ]; then
            echo 'ID:        RUSTSEC-0000-0001'
            exit 1
        fi
        ;;
    *) exit 91 ;;
esac
"#
            ),
        );
        stubs.write("node", "#!/bin/sh\necho 'v22.0.0-stub'\n");
        stubs.write(
            "tsc",
            "#!/bin/sh\ncase \"$1\" in -v) echo 'Version stub';; -p) echo 'tsc ran';; *) exit 92;; esac\n",
        );
        stubs.write(
            "hygiene",
            &format!(
                "#!/bin/sh\necho 'hygiene stub ran'\nexit {}\n",
                if case == "hygiene-failed" { 1 } else { 0 }
            ),
        );
        stubs.write("cc", "#!/bin/sh\necho 'cc stub'\necho 'second cc line'\n");
        stubs.write(
            "git",
            &format!(
                r#"#!/bin/sh
case "$*" in
    'rev-parse HEAD') echo '0123456789abcdef0123456789abcdef01234567' ;;
    'status --porcelain')
        if [ '{case}' = moved-goldens ]; then
            echo ' M corpus/accept/x.expected'
            echo ' M examples/e01.expected'
            echo ' M examples/host/expected.txt'
            echo ' M corpus/goldens/a99-shape.txt'
            echo 'D  codegen/tests/lir-goldens/corpus.txt'
            echo ' M codegen/tests/fixtures/p21-allocation-metadata.inc'
            echo ' M codegen/src/lib.rs'
        fi
        ;;
    "-C $ADVISORY_DB log -1 --format=%ct")
        if [ '{case}' = audit-unreadable ]; then exit 1; fi
        echo '{commit_time}'
        ;;
    "-C $ADVISORY_DB log -1 --format=%H")
        if [ '{case}' = audit-unreadable ]; then exit 1; fi
        echo '{AUDIT_HASH}'
        ;;
    *) exit 93 ;;
esac
"#
            ),
        );
        stubs
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.dir.join(name);
        std::fs::write(&path, text).unwrap();
        assert!(Command::new("chmod")
            .arg("+x")
            .arg(path)
            .status()
            .unwrap()
            .success());
    }

    fn command(&self, shape: &str) -> Command {
        let mut command = Command::new("sh");
        command
            .arg(root().join("tools/gate.sh"))
            .arg(shape)
            .current_dir(root())
            .env("CARGO", self.dir.join("cargo"))
            .env("NODE", self.dir.join("node"))
            .env("TSC", self.dir.join("tsc"))
            .env("CC", self.dir.join("cc"))
            .env("GIT", self.dir.join("git"))
            .env("HYGIENE", self.dir.join("hygiene"))
            .env("ADVISORY_DB", self.advisory_db())
            .env("CARGO_HOME", self.cargo_home());
        command
    }

    fn advisory_db(&self) -> PathBuf {
        self.dir.join("advisory-db")
    }

    fn cargo_home(&self) -> PathBuf {
        self.dir.join("cargo-home")
    }

    fn run(&self, shape: &str) -> std::process::Output {
        self.command(shape).output().unwrap()
    }
}

impl Drop for Stubs {
    fn drop(&mut self) {
        // Remove only records that name this case's unique stub directory.
        for path in gate_records().difference(&self.records_before) {
            if std::fs::read_to_string(path)
                .is_ok_and(|record| record.contains(self.dir.to_string_lossy().as_ref()))
            {
                std::fs::remove_file(path).expect("delete the case's gate record");
            }
        }
        std::fs::remove_dir_all(&self.dir).unwrap();
    }
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

fn gate_records() -> BTreeSet<PathBuf> {
    let dir = root().join("target/gate");
    if !dir.exists() {
        return BTreeSet::new();
    }
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

fn diagnostic(stdout: &str) -> String {
    stdout.lines().map(|line| format!("| {line}\n")).collect()
}

fn command_argument(argument: &str) -> String {
    // Quote empty arguments or characters outside [a-zA-Z0-9_./:=+-].
    if !argument.is_empty()
        && argument
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./:=+-".contains(c))
    {
        argument.to_owned()
    } else {
        format!("'{}'", argument.replace('\'', "'\\''"))
    }
}

/// Checks the record path, the verdict line, and the header. The header
/// check holds compiler.md section 361.3 item 1 (f) for every case: the
/// `cargo audit` version line follows the `cc` line.
fn assert_record(output: &std::process::Output, shape: &str, expected: &str) -> String {
    let stdout = String::from_utf8(output.stdout.clone()).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    assert!(lines.len() >= 2, "{}", diagnostic(&stdout));
    let path = lines[lines.len() - 2];
    assert!(path.starts_with("target/gate/"), "| {path}");
    assert!(path.ends_with(&format!("-{shape}.md")), "| {path}");
    let stamp = &path["target/gate/".len()..][..16];
    assert_eq!(&stamp[8..9], "T");
    assert_eq!(&stamp[15..], "Z");
    assert!(stamp[..8].bytes().all(|b| b.is_ascii_digit()));
    assert!(stamp[9..15].bytes().all(|b| b.is_ascii_digit()));
    assert!(root().join(path).is_file());
    let record = std::fs::read_to_string(root().join(path)).unwrap();
    assert_eq!(*lines.last().unwrap(), expected);
    assert_eq!(record.lines().last().unwrap(), expected);
    assert!(record.starts_with(&format!(
        "shape: {shape}\nUTC: {stamp}\nrevision: 0123456789abcdef0123456789abcdef01234567\ndirty: "
    )));
    assert!(
        record.contains("cargo stub\nv22.0.0-stub\nVersion stub\ncc stub\ncargo-audit stub\n```\n")
    );
    record
}

#[test]
fn quick_step_timeout_fails_with_a_passing_control() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("timeout");
    let output = stubs
        .command("quick")
        .env("GATE_STEP_TIMEOUT", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "quick",
        "gate quick 0123456789abcdef0123456789abcdef01234567 clean debug 0/0/0 skips 0 goldens-moved 0 exit 1",
    );
    let debug = record.split("## debug\n").nth(1).unwrap();
    let status = debug
        .lines()
        .find_map(|line| line.strip_prefix("exit status: "))
        .unwrap()
        .parse::<i32>()
        .unwrap();
    assert_ne!(status, 0);
    assert!(debug.contains(
        "\ngate-timeout: step debug stopped at the 1 second bound (compiler.md 102 rule 3b)\n"
    ));
    assert!(!record.contains("gate-timeout-unenforced:"));

    let output = stubs
        .command("quick")
        .env("GATE_STEP_TIMEOUT", "10")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let record = assert_record(
        &output,
        "quick",
        "gate quick 0123456789abcdef0123456789abcdef01234567 clean debug 0/0/0 skips 0 goldens-moved 0 exit 0",
    );
    assert!(record.contains("## debug\n"));
    assert!(!record.contains("gate-timeout:"));
    assert!(!record.contains("gate-timeout-unenforced:"));
}

#[test]
fn quick_step_timeout_unenforced_still_passes() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("timeout-unenforced");
    let output = stubs
        .command("quick")
        .env("GATE_STEP_TIMEOUT", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let record = assert_record(
        &output,
        "quick",
        "gate quick 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 skips 0 goldens-moved 0 exit 0",
    );
    let debug = record.split("## debug\n").nth(1).unwrap();
    assert!(debug.contains("\nexit status: 0\n"));
    assert!(debug.contains(
        "\ngate-timeout-unenforced: step debug ran past the 1 second bound and the signal did not reach it\n"
    ));
    assert!(!record.contains("gate-timeout:"));
}

#[test]
fn quick_sums_results_and_lists_skip() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("skip");
    let output = stubs.run("quick");
    assert_eq!(output.status.code(), Some(0));
    let record = assert_record(
        &output,
        "quick",
        "gate quick 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 skips 1 goldens-moved 0 exit 0",
    );
    assert!(record.contains("tests: 5/0/3\ngate-skip count: 1\n```text\ngate-skip: stub_suite unset fixture variable\n```"));
    assert!(
        record.contains(" test --offline --locked --workspace --no-fail-fast\nenvironment: none\n")
    );
    assert!(!record.contains("## release\n"));
    // compiler.md section 361.3 item 1 (e): `quick` runs no audit step.
    assert!(!record.contains("## audit\n"));
    assert!(!record.contains("audit stub ran"));
    assert!(!record.contains("advisory-db:"));
}

#[test]
fn full_fails_on_release_skip() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("skip");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 release 5/0/3 skips 1/1 clippy 7/18/13 goldens-moved 0 exit 1",
    );
    let release = record.split("## release\n").nth(1).unwrap();
    // §85: the record names the release step's own environment.
    assert!(release.contains(" test --offline --locked --workspace --no-fail-fast --release\nenvironment: SUBSCRIPT_FULL_INTERPRETER_SWEEP=1\n"));
    assert!(release.contains("tests: 5/0/3\ngate-skip count: 1\n```text\ngate-skip: stub_suite unset fixture variable\n```"));
    assert!(release.contains("release sweep: 1"));
    assert!(release.contains(&format!(
        "## hygiene\ncommand: {}\n",
        command_argument(&stubs.dir.join("hygiene").display().to_string())
    )));
}

#[test]
fn quick_stops_at_build_warning() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("warning");
    let output = stubs.run("quick");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "quick",
        "gate quick 0123456789abcdef0123456789abcdef01234567 clean debug 0/0/0 skips 0 goldens-moved 0 exit 1",
    );
    assert!(
        record.contains(" build --offline --locked --workspace --all-targets\nenvironment: none\n")
    );
    assert!(record.contains("stderr:\n```text\nwarning: build warning\n"));
    assert!(!record.contains("## debug\n"));
    assert!(!record.contains(" test --offline"));
}

#[test]
fn full_continues_after_failed_tests() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("failed");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 2/1/0 release 2/1/0 skips 0/0 clippy 7/18/13 goldens-moved 0 exit 1",
    );
    assert!(record.contains("exit status: 1\ntests: 2/1/0\ngate-skip count: 0\n"));
    assert!(record.contains("release sweep: 1"));
    assert!(record.contains("stdout:\n```text\ntsc ran\n"));
    let hygiene = record.split("## hygiene\n").nth(1).unwrap();
    assert!(hygiene.contains("stdout:\n```text\nhygiene stub ran\n"));
    assert!(record.find("## tsc\n").unwrap() < record.find("## hygiene\n").unwrap());
    assert_eq!(
        hygiene
            .lines()
            .filter(|line| line.starts_with("## "))
            .collect::<Vec<_>>(),
        ["## audit", "## Modified or deleted goldens"]
    );

    assert!(record.contains(&format!(
        "## hygiene\ncommand: {}\nenvironment: none\n",
        command_argument(&stubs.dir.join("hygiene").display().to_string())
    )));
}

#[test]
fn full_fails_above_codegen_clippy_baseline() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("clippy");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 release 5/0/3 skips 0/0 clippy 7/18/14 goldens-moved 0 exit 1",
    );
    assert!(record
        .contains(" clippy --offline --locked --workspace --all-targets\nenvironment: none\n"));
    assert!(record.contains("warning: `subscript-codegen` (lib) generated 14 warnings"));
    assert!(record.contains(&format!(
        "## hygiene\ncommand: {}\n",
        command_argument(&stubs.dir.join("hygiene").display().to_string())
    )));
}

#[test]
fn unknown_shape_has_usage_and_exit_two() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("unused");
    let output = stubs.run("unknown");
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "usage: tools/gate.sh <quick|full>\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn full_stops_at_build_warning_without_unrun_fields() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("warning");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 0/0/0 skips 0 goldens-moved 0 exit 1",
    );
    assert!(record.contains("stderr:\n```text\nwarning: build warning\n"));
    assert!(!record.contains("## debug\n"));
    assert!(!record.contains("## release\n"));
    assert!(!record.contains("## clippy\n"));
}

/// The plain stub run in `full`. compiler.md section 361.3 item 1 (a):
/// a database at the age limit passes (section 363 rule 3), and `audit`
/// is the last step block. It is the control of section 363
/// acceptance 2: its `CARGO_HOME` has no `audit.toml`.
#[test]
fn full_passes_at_all_clippy_baselines() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("plain");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(0));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 release 5/0/3 skips 0/0 clippy 7/18/13 goldens-moved 0 exit 0",
    );
    assert!(record.contains(&format!(
        "## hygiene\ncommand: {}\nenvironment: none\n",
        command_argument(&stubs.dir.join("hygiene").display().to_string())
    )));
    assert!(record.contains("tests: 5/0/3\ngate-skip count: 0\n"));
    let audit = audit_block(&record);
    assert!(audit.starts_with(&audit_command(&stubs)), "| {audit}");
    assert!(audit.contains(&format!(
        "\nexit status: 0\nadvisory-db: {} commit {AUDIT_HASH} age-days 90\ntests: ",
        stubs.advisory_db().display()
    )));
    assert!(audit.contains("stdout:\n```text\naudit stub ran\n"));
    assert!(!audit.contains("gate-audit-stale:"));
    assert!(!audit.contains("gate-audit-config:"));
}

#[test]
fn full_fails_above_compiler_clippy_baseline() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("clippy-compiler");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 release 5/0/3 skips 0/0 clippy 8/18/13 goldens-moved 0 exit 1",
    );
    assert!(record.contains("warning: `subscript-compiler` (lib) generated 8 warnings"));
    assert!(record.contains(&format!(
        "## hygiene\ncommand: {}\n",
        command_argument(&stubs.dir.join("hygiene").display().to_string())
    )));
}

#[test]
fn full_fails_above_runtime_clippy_baseline() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("clippy-runtime");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 release 5/0/3 skips 0/0 clippy 7/19/13 goldens-moved 0 exit 1",
    );
    assert!(record.contains("warning: `subscript-runtime` (lib) generated 19 warnings"));
    assert!(record.contains(&format!(
        "## hygiene\ncommand: {}\n",
        command_argument(&stubs.dir.join("hygiene").display().to_string())
    )));
}

/// §85 rule 5: the moved-golden list is a `.expected` file, an
/// `expected.txt` file, or a path with a `golden` or `goldens`
/// component, under `corpus/` or `examples/`; every file under
/// `codegen/tests/lir-goldens/`; every file under
/// `codegen/tests/fixtures/`. The stub holds one line for each of the
/// five forms, and a second `.expected` line for the `examples/` prefix.
/// `codegen/src/lib.rs` is the negative control.
#[test]
fn moved_goldens_are_listed_without_failure() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("moved-goldens");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(0));
    const MOVED: &str = concat!(
        " M corpus/accept/x.expected\n",
        " M examples/e01.expected\n",
        " M examples/host/expected.txt\n",
        " M corpus/goldens/a99-shape.txt\n",
        "D  codegen/tests/lir-goldens/corpus.txt\n",
        " M codegen/tests/fixtures/p21-allocation-metadata.inc\n"
    );
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 dirty:7 debug 5/0/3 release 5/0/3 skips 0/0 clippy 7/18/13 goldens-moved 6 exit 0",
    );
    assert!(record.contains(&format!(
        "dirty: 7\n```text\n{MOVED} M codegen/src/lib.rs\n```"
    )));
    let goldens = record
        .split("## Modified or deleted goldens\n")
        .nth(1)
        .unwrap();
    assert!(
        goldens.starts_with(&format!("```text\n{MOVED}```\n")),
        "| {goldens}"
    );
    assert!(!goldens.contains("codegen/src/lib.rs"));
}

// Case (i): Windows has no POSIX signal path to the script (compiler.md §85.3).
#[cfg(unix)]
struct RunningChild(std::process::Child);

#[cfg(unix)]
impl Drop for RunningChild {
    fn drop(&mut self) {
        if self.0.try_wait().unwrap().is_none() {
            self.0.kill().expect("stop the unfinished stub run");
        }
        self.0.wait().expect("reap the stub run");
    }
}

#[test]
#[cfg(unix)]
fn term_during_debug_deletes_the_partial_record() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("sleep");
    let mut child = RunningChild(
        stubs
            .command("full")
            .env("TMPDIR", &stubs.dir)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap(),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    // The marker proves that TERM reaches the sleep inside the debug step.
    // Completed steps name this run's unique stub directory in its record.
    let record = loop {
        if stubs.dir.join("test-started").exists() {
            if let Some(record) = gate_records().into_iter().find(|path| {
                std::fs::read_to_string(path)
                    .is_ok_and(|record| record.contains(stubs.dir.to_string_lossy().as_ref()))
            }) {
                break record;
            }
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "stub exited before its test step"
        );
        assert!(
            std::time::Instant::now() < deadline,
            "stub test step did not start"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    assert!(Command::new("kill")
        .arg("-TERM")
        .arg(child.0.id().to_string())
        .status()
        .unwrap()
        .success());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "TERM did not end the stub run"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    assert!(!status.success());
    // Assert before Stubs::drop, so test cleanup cannot hide a script defect.
    assert!(
        !record.exists(),
        "the interrupted run's reserved record still exists"
    );
    assert!(!std::fs::read_dir(&stubs.dir).unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("subscript-gate.")
    }));
}

#[test]
fn full_fails_on_hygiene_failure() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("hygiene-failed");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 release 5/0/3 skips 0/0 clippy 7/18/13 goldens-moved 0 exit 1",
    );
    let hygiene = record.split("## hygiene\n").nth(1).unwrap();
    assert!(hygiene.contains("stdout:\n```text\nhygiene stub ran\n"));
    assert!(hygiene.contains("exit status: 1\n"));
}

#[test]
fn hygiene_script_appears_only_as_the_default() {
    let script = std::fs::read_to_string(root().join("tools/gate.sh")).unwrap();
    let lines: Vec<_> = script
        .lines()
        .filter(|line| line.contains("tools/hygiene.sh"))
        .collect();
    assert_eq!(lines, ["HYGIENE=${HYGIENE:-tools/hygiene.sh}"]);
    assert!(script.contains("run hygiene \"$HYGIENE\""));
}

/// Returns the `audit` block, and checks that it is the last step block.
fn audit_block(record: &str) -> &str {
    let audit = record.split("\n## audit\n").nth(1).unwrap();
    assert!(record.find("\n## hygiene\n").unwrap() < record.find("\n## audit\n").unwrap());
    assert_eq!(
        audit
            .lines()
            .filter(|line| line.starts_with("## "))
            .collect::<Vec<_>>(),
        ["## Modified or deleted goldens"]
    );
    audit
}

fn audit_command(stubs: &Stubs) -> String {
    format!(
        "command: {} audit --no-fetch --no-yanked --db {}\n",
        command_argument(&stubs.dir.join("cargo").display().to_string()),
        command_argument(&stubs.advisory_db().display().to_string())
    )
}

/// compiler.md section 361.3 item 1 (b): a vulnerability fails the step.
#[test]
fn full_audit_fails_on_a_vulnerability() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("audit-vulnerable");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 release 5/0/3 skips 0/0 clippy 7/18/13 goldens-moved 0 exit 1",
    );
    let audit = audit_block(&record);
    assert!(audit.starts_with(&audit_command(&stubs)), "| {audit}");
    assert!(audit.contains("\nexit status: 1\nadvisory-db: "));
    assert!(audit.contains("stdout:\n```text\naudit stub ran\nID:        RUSTSEC-0000-0001\n"));
    assert!(!audit.contains("gate-audit-stale:"));
}

/// compiler.md section 361.3 item 1 (c): a stale database fails the
/// step, and the command still runs (rule 8).
#[test]
fn full_audit_fails_on_a_stale_database() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("audit-stale");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 release 5/0/3 skips 0/0 clippy 7/18/13 goldens-moved 0 exit 1",
    );
    let audit = audit_block(&record);
    assert!(audit.starts_with(&audit_command(&stubs)), "| {audit}");
    assert!(audit.contains(&format!(
        "\nexit status: 0\nadvisory-db: {} commit {AUDIT_HASH} age-days 91\ngate-audit-stale: the advisory database is 91 days old; the limit is 90\ntests: ",
        stubs.advisory_db().display()
    )));
    assert!(audit.contains("stdout:\n```text\naudit stub ran\n"));
}

/// compiler.md section 361.3 item 1 (d): an unreadable database fails
/// the step, and the command still runs (rule 8).
#[test]
fn full_audit_fails_on_an_unreadable_database() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("audit-unreadable");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 release 5/0/3 skips 0/0 clippy 7/18/13 goldens-moved 0 exit 1",
    );
    let audit = audit_block(&record);
    assert!(audit.starts_with(&audit_command(&stubs)), "| {audit}");
    assert!(audit.contains(&format!(
        "\nexit status: 0\nadvisory-db: {} unreadable\ntests: ",
        stubs.advisory_db().display()
    )));
    assert!(audit.contains("stdout:\n```text\naudit stub ran\n"));
    assert!(!audit.contains("gate-audit-stale:"));
}

/// compiler.md section 363 acceptance 2: an `audit.toml` in `CARGO_HOME`
/// fails the step (rule 1), and the command still runs (rule 2).
#[test]
fn full_audit_fails_on_a_configuration_file() {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stubs = Stubs::new("audit-config");
    let output = stubs.run("full");
    assert_eq!(output.status.code(), Some(1));
    let record = assert_record(
        &output,
        "full",
        "gate full 0123456789abcdef0123456789abcdef01234567 clean debug 5/0/3 release 5/0/3 skips 0/0 clippy 7/18/13 goldens-moved 0 exit 1",
    );
    let audit = audit_block(&record);
    assert!(audit.starts_with(&audit_command(&stubs)), "| {audit}");
    assert!(audit.contains(&format!(
        "\nexit status: 0\nadvisory-db: {} commit {AUDIT_HASH} age-days 90\ngate-audit-config: {} exists; the gate takes no audit configuration\ntests: ",
        stubs.advisory_db().display(),
        stubs.cargo_home().join("audit.toml").display()
    )), "| {audit}");
    assert!(audit.contains("stdout:\n```text\naudit stub ran\n"));
    assert!(!audit.contains("gate-audit-stale:"));
}
