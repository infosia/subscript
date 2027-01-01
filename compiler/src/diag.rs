//! Diagnostics: stable rule codes, source positions, and messages.

use std::fmt;

use crate::divergence::Divergence;

/// Stable rule code carried by every diagnostic.
///
/// Codes are the tested contract (`specs/blocks/compiler.md` §6); they are
/// never renumbered. No rule takes `S015`, and none will (§33.4).
/// `S100` is the catch-all for constructs outside the decided surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RuleCode {
    /// `any` is not part of the language.
    S001,
    /// No dynamic code evaluation (`eval`, `new Function`).
    S002,
    /// No prototype mutation.
    S003,
    /// Nominal types are closed (no undeclared properties).
    S004,
    /// No structural substitution between nominal types.
    S005,
    /// Value classes do not inherit.
    S006,
    /// Bare `number` rejected; sized numeric types are mandatory (C3).
    S007,
    /// Numeric literal invalid for its context (out of range, or a
    /// fractional literal in an integer context) (C4).
    S008,
    /// A capturing lambda may not escape its defining function (C5).
    S009,
    /// An exception form outside the decided exception surface (C6).
    S010,
    /// Unions are limited to nullable handles (including value-class boxes);
    /// nullable values must be narrowed before member access (C7, §33.5).
    S011,
    /// `T | undefined` is legal only as the result type of a function
    /// declaration or a class method, or the type of a local, field, required
    /// parameter, or module variable (C7, §455).
    S012,
    /// Promise object construction, unsupported combinators, and un-awaited async calls
    /// are rejected; Q34 exposes no Promise object surface (C8).
    S013,
    /// Out-of-subset standard-library use, or arithmetic on storage-only
    /// `f16` (Q23).
    S014,
    /// Every name must bind to a declaration.
    S016,
    /// One namespace cannot contain two declarations of the same name.
    S017,
    /// A receiver type must declare each accessed member.
    S018,
    /// Catch-all: construct outside the decided language surface.
    S100,
}

impl RuleCode {
    /// Every stable rule code, in numeric order.
    pub const ALL: [Self; 18] = [
        Self::S001,
        Self::S002,
        Self::S003,
        Self::S004,
        Self::S005,
        Self::S006,
        Self::S007,
        Self::S008,
        Self::S009,
        Self::S010,
        Self::S011,
        Self::S012,
        Self::S013,
        Self::S014,
        Self::S016,
        Self::S017,
        Self::S018,
        Self::S100,
    ];

    /// The stable textual form of the code, e.g. `"S007"`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            RuleCode::S001 => "S001",
            RuleCode::S002 => "S002",
            RuleCode::S003 => "S003",
            RuleCode::S004 => "S004",
            RuleCode::S005 => "S005",
            RuleCode::S006 => "S006",
            RuleCode::S007 => "S007",
            RuleCode::S008 => "S008",
            RuleCode::S009 => "S009",
            RuleCode::S010 => "S010",
            RuleCode::S011 => "S011",
            RuleCode::S012 => "S012",
            RuleCode::S013 => "S013",
            RuleCode::S014 => "S014",
            RuleCode::S016 => "S016",
            RuleCode::S017 => "S017",
            RuleCode::S018 => "S018",
            RuleCode::S100 => "S100",
        }
    }

    /// A one-line explanation of the rule enforced by this code.
    #[must_use]
    pub fn explanation(self) -> &'static str {
        match self {
            RuleCode::S001 => "`any` is not part of the language.",
            RuleCode::S002 => "No dynamic code evaluation (`eval`, `new Function`).",
            RuleCode::S003 => "No prototype mutation.",
            RuleCode::S004 => "Nominal types are closed (no undeclared properties).",
            RuleCode::S005 => "No structural substitution between nominal types.",
            RuleCode::S006 => "Value classes do not inherit.",
            RuleCode::S007 => "Bare `number` is rejected; sized numeric types are mandatory.",
            RuleCode::S008 => {
                "Numeric literals must fit their context and be integral in an integer context."
            }
            RuleCode::S009 => "A borrowed capture stays in its defining function and each captured counted binding block; a task group requires one lexical owner.",
            RuleCode::S010 => {
                "An exception form outside the decided exception surface is rejected."
            }
            RuleCode::S011 => {
                "Unions are limited to nullable handles, including value-class boxes; nullable values must be narrowed before member access."
            }
            RuleCode::S012 => "`T | undefined` is legal only as the result type of a function declaration or a class method, and as the type of a local, a field, a required parameter, or a module variable; the `undefined` token is also legal in the initializer of a local, field, or module variable with a `T | undefined` type, at required `T | undefined` arguments, at optional arguments, and as an assignment value, a conditional operand, or a nullish fallback for a `T | undefined` type.",
            RuleCode::S013 => {
                "Promise constructors and unsupported combinators are not in the language; every async handle must have an awaited completion."
            }
            RuleCode::S014 => {
                "Out-of-subset standard-library use and arithmetic on storage-only `f16` are rejected."
            }
            RuleCode::S016 => "Every type, value, and imported name must bind to a declaration.",
            RuleCode::S017 => {
                "One namespace cannot contain two declarations of the same name."
            }
            RuleCode::S018 => "A receiver type must declare each accessed member.",
            RuleCode::S100 => "Constructs outside the decided language surface are rejected.",
        }
    }
}

impl fmt::Display for RuleCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A TypeScript source position: file name, 1-based line, 1-based column.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Pos {
    /// Name of the source file as supplied to the checker.
    pub file: String,
    /// 1-based line number.
    pub line: u32,
    /// 1-based column number.
    pub col: u32,
}

impl Pos {
    /// Builds the reserved caller position of compiler contract §426 rule 2.
    #[must_use]
    pub fn caller_position() -> Self {
        Self::new("<subscript caller position>", 0, 0)
    }

    /// Tests whether this position requires the position received by a helper.
    #[must_use]
    pub fn is_caller_position(&self) -> bool {
        self.file == "<subscript caller position>" && self.line == 0 && self.col == 0
    }

    /// Builds a position.
    #[must_use]
    pub fn new(file: impl Into<String>, line: u32, col: u32) -> Self {
        Pos {
            file: file.into(),
            line,
            col,
        }
    }
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.col)
    }
}

/// One rejection produced by the checker.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Diagnostic {
    /// The stable rule code.
    pub code: RuleCode,
    /// Free-form human-readable message.
    pub message: String,
    /// Position of the offending construct.
    pub pos: Pos,
    /// The TypeScript divergence that this rejection reports.
    pub divergence: Option<Divergence>,
    /// A form-specific example that replaces the generic divergence example.
    pub example: Option<&'static crate::divergence::DivergenceEntry>,
    /// A site-specific rule that replaces the rule-code explanation.
    pub rule: Option<&'static str>,
    /// True when import or export resolution owns this failure.
    pub resolution: bool,
    /// A form-specific instruction that accompanies the diagnostic.
    pub note: Option<&'static str>,
}

impl Diagnostic {
    /// Returns the rule, note, and example lines with a fixed two-space indent,
    /// without a source excerpt or trailing newline.
    #[must_use]
    pub fn detail_lines(&self) -> String {
        let (rule, example) = self.detail_fields();
        crate::diag_render::render_detail_lines(rule, self.note, example, "  ")
    }

    pub(crate) fn detail_fields(
        &self,
    ) -> (&'static str, Option<crate::divergence::DivergenceEntry>) {
        (
            self.rule.unwrap_or_else(|| self.code.explanation()),
            self.divergence
                .map(|divergence| self.example.copied().unwrap_or_else(|| divergence.entry()))
                .or_else(|| self.example.filter(|entry| entry.ts.is_empty()).copied()),
        )
    }

    /// Builds a diagnostic.
    #[must_use]
    pub fn new(code: RuleCode, message: impl Into<String>, pos: Pos) -> Self {
        let reserved = pos.is_caller_position();
        Diagnostic {
            code,
            message: message.into(),
            pos,
            divergence: None,
            example: None,
            rule: None,
            resolution: false,
            note: reserved.then_some(
                "the fault is in a helper that the compiler made for a JSON call of this module",
            ),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pos.is_caller_position() || self.pos.file.is_empty() {
            write!(f, "{} [{}]", self.message, self.code)
        } else {
            write!(f, "{}: {} [{}]", self.pos, self.message, self.code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_lines_include_overrides_and_keep_display_on_one_line() {
        // Cost: two detail renders; no checker or filesystem work.
        let started = std::time::Instant::now();
        let mut d = Diagnostic::new(RuleCode::S007, "bare number", Pos::new("a.ts", 1, 1));
        assert_eq!(
            d.detail_lines(),
            format!("  = rule: {}", d.code.explanation())
        );
        d.rule = Some("custom rule");
        d.note = Some("custom note");
        d.divergence = Some(Divergence::BareNumber);
        let details = d.detail_lines();
        assert!(details.starts_with("  = rule: custom rule\n  = note: custom note\n"));
        assert!(details.contains("= subscript:"));
        assert!(!details.ends_with('\n'));
        assert_eq!(d.to_string(), "a.ts:1:1: bare number [S007]");
        eprintln!("cost: {:?}", started.elapsed());
    }

    #[test]
    fn rule_code_display_matches_as_str() {
        assert_eq!(RuleCode::S001.as_str(), "S001");
        assert_eq!(RuleCode::S100.to_string(), "S100");
    }

    #[test]
    fn every_rule_code_has_an_explanation() {
        // A retired code is never assigned again (§99.3), so the list
        // holds gaps and the remaining codes keep their numbers.
        assert_eq!(
            RuleCode::ALL.map(RuleCode::as_str),
            [
                "S001", "S002", "S003", "S004", "S005", "S006", "S007", "S008", "S009", "S010",
                "S011", "S012", "S013", "S014", "S016", "S017", "S018", "S100",
            ]
        );
        for code in RuleCode::ALL {
            assert!(!code.explanation().is_empty(), "{code}");
            assert!(!code.explanation().contains('\n'), "{code}");
        }
    }

    #[test]
    fn pos_display_is_file_line_col() {
        let p = Pos::new("a.ts", 3, 7);
        assert_eq!(p.to_string(), "a.ts:3:7");
    }

    #[test]
    fn caller_position_is_reserved_and_distinct_from_source_and_host_positions() {
        let reserved = Pos::caller_position();
        assert!(reserved.is_caller_position());
        assert!(!Pos::new("", 0, 0).is_caller_position());
        assert!(!Pos::new("source.ts", 1, 1).is_caller_position());
        assert!(!Pos::new(reserved.file.clone(), 1, 0).is_caller_position());
        assert!(!Pos::new(reserved.file, 0, 1).is_caller_position());
    }

    #[test]
    fn diagnostic_display_contains_code_and_pos() {
        let d = Diagnostic::new(RuleCode::S007, "bare number", Pos::new("a.ts", 1, 1));
        assert!(!d.resolution);
        let s = d.to_string();
        assert!(s.contains("S007"));
        assert!(s.contains("a.ts:1:1"));
    }
}

#[cfg(test)]
mod caller_diagnostic_tests {
    use super::*;
    #[test]
    fn reserved_diagnostic_has_no_source_location() {
        let d = Diagnostic::new(RuleCode::S100, "frame too large", Pos::caller_position());
        assert_eq!(d.code, RuleCode::S100);
        assert_eq!(d.message, "frame too large");
        assert!(d.pos.is_caller_position());
        let mut raw = d.clone();
        raw.pos = Pos::caller_position();
        let rendered = crate::diag_render::render_diagnostics(&[], &[raw.clone()]);
        assert!(!rendered.contains("<subscript caller position>"));
        assert!(!rendered.contains(" --> "));
        assert!(rendered.contains("error[S100]: frame too large"));
        assert_eq!(rendered.matches("= note:").count(), 1);
        assert!(!raw.to_string().contains("<subscript caller position>"));
        assert!(d
            .detail_lines()
            .contains("helper that the compiler made for a JSON call of this module"));
        assert!(!d.to_string().contains("<subscript caller position>"));
    }
}
