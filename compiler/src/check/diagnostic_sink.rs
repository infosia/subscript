//! Stores ordered checker diagnostics (compiler.md §103).
use super::*;
impl DiagnosticSink {
    pub(super) fn push(&self, mut diagnostic: Diagnostic) {
        if diagnostic.pos.is_caller_position() {
            diagnostic.note = Some(
                "the fault is in a helper that the compiler made for a JSON call of this module",
            );
        }
        self.0.borrow_mut().push(diagnostic);
    }

    pub(super) fn extend(&self, diagnostics: impl IntoIterator<Item = Diagnostic>) {
        for diagnostic in diagnostics {
            self.push(diagnostic);
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    pub(super) fn len(&self) -> usize {
        self.0.borrow().len()
    }

    /// A copy of each diagnostic after the first `start`.
    pub(super) fn since(&self, start: usize) -> Vec<Diagnostic> {
        self.0.borrow().get(start..).unwrap_or_default().to_vec()
    }

    /// Drops each diagnostic after the first `start` that is equal to one
    /// in `earlier`.
    pub(super) fn drop_repeats(&self, start: usize, earlier: &[Diagnostic]) {
        let mut diagnostics = self.0.borrow_mut();
        let mut index = 0;
        diagnostics.retain(|diagnostic| {
            let keep = index < start
                || !earlier.iter().any(|first| {
                    first.code == diagnostic.code
                        && first.message == diagnostic.message
                        && first.pos == diagnostic.pos
                });
            index += 1;
            keep
        });
    }

    pub(super) fn take(&self) -> Vec<Diagnostic> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}
