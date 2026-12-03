//! The position rule of a capture: a lambda captures a binding that has
//! no write after it by value (compiler.md §376 rules 4 to 13).
use super::rejection::RejectionSite;
use super::{Checker, FnCtx, Local};
use crate::parse::assignment::{BindingAssignment, WriteKind, WriteSite, Writes};

/// The cause of a write that can run after a lambda (compiler.md §376
/// rule 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LaterWrite {
    /// The write is at the start of the lambda or after it.
    After,
    /// The write and the lambda are in one loop.
    Loop,
    /// The write and the lambda are in one `switch`, and the lambda is in
    /// a `case` test that can run before the write.
    CaseTest,
    /// The write is in a function that can run later.
    Function,
}

/// The stability of a binding at the start of a lambda (compiler.md §376
/// rules 4, 5, and 12).
#[derive(Debug)]
pub(crate) struct Stability<'a> {
    /// The first write in source order that can run after the lambda, and
    /// its cause. `None` if the binding is stable.
    pub later: Option<(&'a WriteSite, LaterWrite)>,
    /// The writes of a stable binding with a function that the test reads
    /// as a staying lambda from the parse record. The check of the program
    /// must establish each such lambda (`WriteIndex::staying`).
    pub assumed: Option<&'a Writes>,
}

/// The stability of a binding with the fact `assignment` at a lambda that
/// starts at `at` (compiler.md §376 rules 4 and 5). A binding with no
/// write is stable. `None` for a binding with no fact of its own.
///
/// A write cannot run after the lambda if the end of its store is before
/// `at` (rule 2), no loop of its site holds `at`, `at` is in no `case` test
/// of a `switch` of its site, and each function of its
/// site is a sync arrow with a direct call that holds `at` in neither the
/// function nor the call. The parse record gives the arrow and the call;
/// such an arrow goes to `assumed` (rule 12). The test searches the
/// regions of the writes; it does not read each site.
pub(crate) fn stability(assignment: &BindingAssignment, at: u32) -> Option<Stability<'_>> {
    let writes = match assignment {
        BindingAssignment::Written(writes) => writes,
        BindingAssignment::NoInitializer => {
            return Some(Stability {
                later: None,
                assumed: None,
            })
        }
        BindingAssignment::Unknown | BindingAssignment::Unassigned => return None,
    };
    let index = &writes.index;
    // The first site at `at` or after it.
    let after = writes.sites.partition_point(|site| site.at < at);
    let mut first = (after < writes.sites.len()).then_some((after, LaterWrite::After));
    let mut earlier = |site: usize, cause: LaterWrite| {
        if first.is_none_or(|(found, _)| site < found) {
            first = Some((site, cause));
        }
    };
    let visit = || {
        #[cfg(test)]
        super::body_check_cost::record_write_site();
    };
    if let Some(site) = index.loops.first_site_at(at, visit) {
        earlier(site, LaterWrite::Loop);
    }
    if let Some(site) = index.case_tests.first_site_at(at, visit) {
        earlier(site, LaterWrite::CaseTest);
    }
    if let Some(site) = index.unconditional {
        earlier(site, LaterWrite::Function);
    }
    if let Some(site) = index.functions.first_site_at(at, visit) {
        earlier(site, LaterWrite::Function);
    }
    let later = first.and_then(|(site, cause)| Some((writes.sites.get(site)?, cause)));
    Some(Stability {
        later,
        assumed: (later.is_none() && !index.staying.is_empty()).then_some(writes),
    })
}

/// True when `tsc` keeps a narrowing fact of a binding in a lambda that
/// starts at `at` (compiler.md §376 problem 4): no function assigns the
/// binding, and the lambda starts after the end of the outermost statement
/// of each assignment. A path store is not an assignment for `tsc`.
pub(crate) fn tsc_keeps_fact(assignment: &BindingAssignment, at: u32) -> bool {
    match assignment {
        BindingAssignment::Written(writes) => {
            !writes.index.assigned_in_function && writes.index.tsc_end.is_none_or(|end| end < at)
        }
        BindingAssignment::Unknown
        | BindingAssignment::Unassigned
        | BindingAssignment::NoInitializer => true,
    }
}

/// True when the lambda with the span `lambda` holds a write site of the
/// binding with the fact `assignment` (compiler.md §377 rules 1 and 7). A
/// site is in the lambda if the lambda is one of the functions that hold
/// it, so a write in a nested lambda is in it, and a store expression
/// that holds the lambda is not. The test is one search of the sorted
/// function spans of the sites.
pub(crate) fn holds_write(assignment: &BindingAssignment, lambda: oxc_span::Span) -> bool {
    match assignment {
        BindingAssignment::Written(writes) => writes
            .index
            .holders
            .binary_search(&(lambda.start, lambda.end))
            .is_ok(),
        BindingAssignment::Unknown
        | BindingAssignment::Unassigned
        | BindingAssignment::NoInitializer => false,
    }
}

/// The start of the outermost of the `crossed` innermost lambdas: the
/// point `L` of a capture (compiler.md §376 rule 6).
pub(crate) fn capture_start(fx: &FnCtx<'_>, crossed: usize) -> u32 {
    fx.frames
        .iter()
        .rev()
        .filter(|frame| frame.is_lambda)
        .take(crossed)
        .last()
        .map_or(0, |frame| frame.start)
}

/// The binding `name` that a lambda body reads from an enclosing function,
/// and the start of the outermost lambda between them.
pub(crate) fn captured_binding<'f>(fx: &'f FnCtx<'_>, name: &str) -> Option<(&'f Local, u32)> {
    let mut crossed = 0;
    for scope in fx.scopes.iter().rev() {
        if let Some(local) = scope.vars.get(name) {
            return Some((local, capture_start(fx, crossed)));
        }
        if scope.fn_boundary {
            crossed += 1;
        }
    }
    None
}

impl Local {
    /// True when a lambda body starts with a narrowing fact of this binding
    /// (compiler.md §376 rules 9 and 10). A binding with no write keeps the
    /// fact (compiler.md §372 rule 1). A binding with a write keeps it if
    /// it is stable at `at` and `tsc` keeps the fact. The rule holds for a
    /// capture by value and by reference.
    pub(crate) fn keeps_fact_at(&self, at: u32) -> bool {
        if self.captured_by_value() {
            return true;
        }
        if self.assignment.sites().is_empty() {
            return false;
        }
        stability(&self.assignment, at).is_some_and(|stability| stability.later.is_none())
            && tsc_keeps_fact(&self.assignment, at)
    }
}

/// The text of a captured binding with a write: the line of the write that
/// rule 8 selects, and its cause if the write is before the lambda
/// (compiler.md §376 rules 8 and 13). With no selected write, the text has
/// the first write.
pub(crate) fn written_binding_text(
    assignment: &BindingAssignment,
    write: Option<(&WriteSite, LaterWrite)>,
) -> String {
    let Some((site, cause)) = write
        .map(|(site, cause)| (site, Some(cause)))
        .or_else(|| assignment.sites().first().map(|site| (site, None)))
    else {
        return match assignment {
            BindingAssignment::NoInitializer => "a `let` with no initializer".to_owned(),
            _ => "which is not a `const` local".to_owned(),
        };
    };
    let line = site.pos.line;
    let text = match site.kind {
        WriteKind::Assignment => format!("which the function assigns at line {line}"),
        WriteKind::PathStore => {
            format!("a value type with a store to its storage at line {line}")
        }
    };
    match cause {
        Some(LaterWrite::Loop) => format!("{text}; the write and the lambda are in one loop"),
        Some(LaterWrite::CaseTest) => format!(
            "{text}; the write and the lambda are in one `switch`, and the `case` test of the \
             lambda can run before the write"
        ),
        Some(LaterWrite::Function) => format!("{text} in a function that can run later"),
        Some(LaterWrite::After) | None => text,
    }
}

/// The S009 message of a capture of a value type binding with a path
/// store by a lambda that is not a staying lambda (compiler.md §375 rule
/// 7): the binding, the line of the store, the copy, and the four forms
/// that are accepted.
fn path_store_capture_message(lambda: &str, name: &str, text: &str) -> String {
    format!(
        "{lambda} captures `{name}`, {text}; the capture is a copy; write the lambda directly as \
         the callback of a built-in such as `forEach`, use a `const` lambda that the function only \
         calls, copy `{name}` into a `const` before the lambda if the lambda only reads it, or use a reference class"
    )
}

/// The parts of a capture that select its S009 site.
pub(crate) struct CaptureForm<'a> {
    /// The name of the binding.
    pub name: &'a str,
    /// True for a capture by an async arrow.
    pub async_capture: bool,
    /// True for a parameter of the function.
    pub parameter: bool,
    /// True for an update of a `for…of` variable (compiler.md §374 rule
    /// 10a).
    pub loop_update: bool,
}

/// The site and the message of a capture of a binding with a write that
/// can run after the lambda (compiler.md §371 rule 7, §374 rule 11, §375
/// rule 7, and §376 rules 8 and 13). `write` is the write that rule 8
/// selects.
pub(crate) fn capture_rejection(
    form: &CaptureForm<'_>,
    assignment: &BindingAssignment,
    write: Option<(&WriteSite, LaterWrite)>,
) -> (RejectionSite, String) {
    let name = form.name;
    let text = written_binding_text(assignment, write);
    let path_store = write
        .map(|(site, _)| site)
        .or_else(|| assignment.sites().first())
        .is_some_and(|site| site.kind == WriteKind::PathStore);
    if path_store {
        let lambda = if form.async_capture {
            "async arrow"
        } else {
            "lambda"
        };
        return (
            RejectionSite::ValueTypePathStoreCapture,
            path_store_capture_message(lambda, name, &text),
        );
    }
    if form.async_capture {
        return (
            if form.loop_update {
                RejectionSite::LoopVariableUpdateCapture
            } else {
                RejectionSite::AsyncArrowCapture
            },
            format!(
                "async arrow captures `{name}`, {text}; copy it into a `const` first, or use a \
                 class with a field"
            ),
        );
    }
    // compiler.md §387: the message names the four accepted
    // forms.
    let message = format!(
        "lambda captures `{name}`, {text}; write the lambda directly as the callback of a \
         built-in such as `forEach`, use a `const` lambda that the function only calls, copy \
         `{name}` into a `const`, or keep the value in a class field"
    );
    let site = if form.parameter {
        RejectionSite::ParameterCapture
    } else if form.loop_update {
        RejectionSite::LoopVariableUpdateCapture
    } else {
        RejectionSite::MutableLocalCapture
    };
    (site, message)
}

/// A capture by value that read a lambda as a staying lambda from the
/// parse record (compiler.md §376 rule 12). The check of the program
/// rejects it if one of the lambdas of `writes.index.staying` is not a
/// staying lambda.
#[derive(Debug)]
pub(crate) struct AssumedStaying {
    /// The writes of the binding.
    pub writes: Writes,
    /// The name of the binding.
    pub name: String,
    /// `CaptureForm::async_capture`.
    pub async_capture: bool,
    /// `CaptureForm::parameter`.
    pub parameter: bool,
    /// `CaptureForm::loop_update`.
    pub loop_update: bool,
    /// The position of the capture.
    pub pos: crate::diag::Pos,
}

impl AssumedStaying {
    /// The site and the message of the capture if the lambda with the
    /// first site `site` is not a staying lambda.
    pub(crate) fn rejection(&self, site: usize) -> (RejectionSite, String) {
        let form = CaptureForm {
            name: &self.name,
            async_capture: self.async_capture,
            parameter: self.parameter,
            loop_update: self.loop_update,
        };
        let assignment = BindingAssignment::Written(self.writes.clone());
        let write = self
            .writes
            .sites
            .get(site)
            .map(|site| (site, LaterWrite::Function));
        capture_rejection(&form, &assignment, write)
    }
}

impl Checker<'_> {
    /// Records a capture by value that read a lambda as a staying lambda
    /// from the parse record (compiler.md §376 rule 12). The record is one
    /// entry for each capture; the message is built only if the check
    /// does not establish the lambda.
    pub(crate) fn note_assumed_staying(
        &mut self,
        stability: &Stability<'_>,
        form: &CaptureForm<'_>,
        pos: &crate::diag::Pos,
    ) {
        if let Some(writes) = stability.assumed {
            self.staying.assume(AssumedStaying {
                writes: writes.clone(),
                name: form.name.to_owned(),
                async_capture: form.async_capture,
                parameter: form.parameter,
                loop_update: form.loop_update,
                pos: pos.clone(),
            });
        }
    }
}
