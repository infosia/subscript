//! Budgeted, Context-cached regular-expression operations
//! (stdlib.md §15).

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use regress::Regex;

use crate::context::{Context, CLASS_REGEX};
use crate::trap::TrapKind;

#[repr(C)]
struct RegexHeader {
    source: *mut u8,
    flags: *mut u8,
}

#[derive(Clone)]
struct CaptureMatch {
    range: Range<usize>,
    captures: Vec<Option<Range<usize>>>,
    named: HashMap<String, Option<Range<usize>>>,
}

impl CaptureMatch {
    fn from_regress(found: regress::Match) -> Self {
        let named = found
            .named_groups()
            .map(|(name, range)| (name.to_string(), range))
            .collect();
        CaptureMatch {
            range: found.range(),
            captures: found.captures.clone(),
            named,
        }
    }

    fn group(&self, index: usize) -> Option<Range<usize>> {
        if index == 0 {
            Some(self.range.clone())
        } else {
            self.captures.get(index - 1).cloned().flatten()
        }
    }
}

struct RegexValue {
    compiled: Arc<Regex>,
    global: bool,
    literal: bool,
    last_match: Option<CaptureMatch>,
}

/// Context-owned compiled-pattern cache and per-RegExp match state.
#[derive(Default)]
pub(crate) struct RegexStore {
    compiled: HashMap<(String, String), Arc<Regex>>,
    values: HashMap<usize, RegexValue>,
    #[cfg(test)]
    compilations: usize,
}

struct CheckedFlags {
    canonical: String,
    engine: String,
    global: bool,
}

fn checked_flags(flags: &str) -> Result<CheckedFlags, String> {
    let mut seen = [false; 128];
    for flag in flags.chars() {
        if flag == 'y' {
            return Err(
                "sticky regular-expression flag `y` requires mutable `RegExp.lastIndex`, which is not in the language"
                    .to_string(),
            );
        }
        if !flag.is_ascii() || !matches!(flag, 'd' | 'g' | 'i' | 'm' | 's' | 'u' | 'v') {
            return Err(format!(
                "unsupported regular-expression flag `{flag}`; supported flags are d, g, i, m, s, u, v"
            ));
        }
        let slot = &mut seen[flag as usize];
        if *slot {
            return Err(format!("duplicate regular-expression flag `{flag}`"));
        }
        *slot = true;
    }
    if seen[usize::from(b'u')] && seen[usize::from(b'v')] {
        return Err("regular-expression flags `u` and `v` are mutually exclusive".to_string());
    }
    let canonical: String = "dgimsuv"
        .chars()
        .filter(|flag| seen[*flag as usize])
        .collect();
    let engine = canonical
        .chars()
        .filter(|flag| !matches!(flag, 'd' | 'g'))
        .collect();
    Ok(CheckedFlags {
        canonical,
        engine,
        global: seen[usize::from(b'g')],
    })
}

fn normalized_source(pattern: &str) -> Vec<u8> {
    if pattern.is_empty() {
        return b"(?:)".to_vec();
    }
    let mut source = Vec::with_capacity(pattern.len());
    let mut escaped = false;
    let mut in_class = false;
    for ch in pattern.chars() {
        match ch {
            '/' if !escaped && !in_class => source.extend_from_slice(b"\\/"),
            '\n' => source.extend_from_slice(b"\\n"),
            '\r' => source.extend_from_slice(b"\\r"),
            '\u{2028}' => source.extend_from_slice(b"\\u2028"),
            '\u{2029}' => source.extend_from_slice(b"\\u2029"),
            _ => {
                let mut utf8 = [0u8; 4];
                source.extend_from_slice(ch.encode_utf8(&mut utf8).as_bytes());
            }
        }

        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if in_class {
            if ch == ']' {
                in_class = false;
            }
        } else if ch == '[' {
            in_class = true;
        }
    }
    source
}

impl RegexStore {
    fn compile(&mut self, pattern: &str, flags: &CheckedFlags) -> Result<Arc<Regex>, String> {
        let key = (pattern.to_string(), flags.canonical.clone());
        if let Some(compiled) = self.compiled.get(&key) {
            return Ok(Arc::clone(compiled));
        }
        let compiled = Arc::new(
            Regex::with_flags(pattern, flags.engine.as_str()).map_err(|error| error.to_string())?,
        );
        self.compiled.insert(key, Arc::clone(&compiled));
        #[cfg(test)]
        {
            self.compilations += 1;
        }
        Ok(compiled)
    }

    fn matcher(&self, handle: *const u8) -> Option<(Arc<Regex>, bool)> {
        self.values
            .get(&(handle as usize))
            .map(|value| (Arc::clone(&value.compiled), value.global))
    }

    fn record(&mut self, handle: *const u8, found: Option<CaptureMatch>) {
        if let Some(value) = self.values.get_mut(&(handle as usize)) {
            value.last_match = found;
        }
    }

    pub(crate) fn value_handles(&self) -> Vec<usize> {
        self.values.keys().copied().collect()
    }

    pub(crate) fn remove_value(&mut self, handle: usize) {
        self.values.remove(&handle);
    }

    pub(crate) fn is_literal(&self, handle: usize) -> bool {
        self.values.get(&handle).is_some_and(|value| value.literal)
    }

    #[cfg(test)]
    pub(crate) fn rekey_value_for_test(&mut self, from: usize, to: usize) {
        let value = self
            .values
            .remove(&from)
            .expect("the test RegExp value must exist");
        assert!(self.values.insert(to, value).is_none());
    }
}

fn trap_regex(ctx: &mut Context, message: impl Into<String>, pos_id: u32) {
    ctx.trap(TrapKind::Regex, message, pos_id);
}

fn subject<'a>(ctx: &mut Context, handle: *const u8, what: &str, pos_id: u32) -> Option<&'a str> {
    if handle.is_null() {
        trap_regex(ctx, format!("{what} is null"), pos_id);
        return None;
    }
    // SAFETY: generated code passes a live language string. Regex operations
    // do not delete or collect it while this stable view is live.
    match std::str::from_utf8(unsafe { ctx.str_view(handle) }) {
        Ok(text) => Some(text),
        Err(_) => {
            ctx.trap(
                TrapKind::Internal,
                format!("{what} is not valid UTF-8"),
                pos_id,
            );
            None
        }
    }
}

fn matcher(ctx: &mut Context, handle: *const u8, pos_id: u32) -> Option<(Arc<Regex>, bool)> {
    if handle.is_null() || !ctx.require_live_handle(handle as usize, pos_id) {
        return None;
    }
    let value = ctx.regex_store().matcher(handle);
    if value.is_none() {
        ctx.trap(
            TrapKind::Internal,
            "RegExp handle is not registered in this Context",
            pos_id,
        );
    }
    value
}

fn find_from(
    compiled: &Regex,
    text: &str,
    start: usize,
    budget: u64,
) -> Result<Option<CaptureMatch>, regress::BudgetExhausted> {
    compiled
        .find_from_budgeted(text, start, budget)
        .map(|found| found.map(CaptureMatch::from_regress))
}

fn budgeted_find(
    ctx: &mut Context,
    compiled: &Regex,
    text: &str,
    start: usize,
    pos_id: u32,
) -> Option<Option<CaptureMatch>> {
    let budget = ctx.regex_budget();
    match find_from(compiled, text, start, budget) {
        Ok(found) => Some(found),
        Err(_) => {
            ctx.trap(
                TrapKind::RegexBudget,
                format!("regular-expression execution exhausted its budget of {budget}"),
                pos_id,
            );
            None
        }
    }
}

fn find_and_record(
    ctx: &mut Context,
    regex: *const u8,
    text: &str,
    pos_id: u32,
) -> Option<Option<CaptureMatch>> {
    let (compiled, _) = matcher(ctx, regex, pos_id)?;
    let found = budgeted_find(ctx, &compiled, text, 0, pos_id)?;
    ctx.regex_store().record(regex, found.clone());
    Some(found)
}

/// Compiles or reuses a cached pattern and allocates one RegExp handle.
pub(crate) fn new(
    ctx: &mut Context,
    pattern_handle: *const u8,
    flags_handle: *const u8,
    pos_id: u32,
) -> *mut u8 {
    let Some(pattern) = subject(ctx, pattern_handle, "RegExp pattern", pos_id) else {
        return std::ptr::null_mut();
    };
    let Some(flags_text) = subject(ctx, flags_handle, "RegExp flags", pos_id) else {
        return std::ptr::null_mut();
    };
    let flags = match checked_flags(flags_text) {
        Ok(flags) => flags,
        Err(error) => {
            trap_regex(ctx, error, pos_id);
            return std::ptr::null_mut();
        }
    };
    let compiled = match ctx.regex_store().compile(pattern, &flags) {
        Ok(compiled) => compiled,
        Err(error) => {
            trap_regex(ctx, format!("invalid regular expression: {error}"), pos_id);
            return std::ptr::null_mut();
        }
    };
    let source = ctx.alloc_str(&normalized_source(pattern), pos_id);
    if source.is_null() {
        return std::ptr::null_mut();
    }
    let canonical_flags = ctx.alloc_str(flags.canonical.as_bytes(), pos_id);
    if canonical_flags.is_null() {
        return std::ptr::null_mut();
    }
    let handle = ctx.alloc(std::mem::size_of::<RegexHeader>(), CLASS_REGEX, pos_id);
    if handle.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: `handle` is a fresh allocation large enough for the header.
    unsafe {
        (handle as *mut RegexHeader).write(RegexHeader {
            source,
            flags: canonical_flags,
        });
    }
    ctx.regex_store().values.insert(
        handle as usize,
        RegexValue {
            compiled,
            global: flags.global,
            literal: false,
            last_match: None,
        },
    );
    handle
}

/// Creates a module literal. Tiers must use this entry for hidden literal globals.
pub(crate) fn literal(
    ctx: &mut Context,
    pattern: *const u8,
    flags: *const u8,
    pos_id: u32,
) -> *mut u8 {
    let handle = new(ctx, pattern, flags, pos_id);
    if let Some(value) = ctx.regex_store().values.get_mut(&(handle as usize)) {
        value.literal = true;
    }
    handle
}

/// Releases the two private strings before the live regex header.
pub(crate) fn free_strings(ctx: &mut Context, payload: usize, _pos_id: u32) {
    // SAFETY: the caller found a live CLASS_REGEX allocation.
    let (source, flags) = unsafe {
        let header = &*(payload as *const RegexHeader);
        (header.source, header.flags)
    };
    ctx.delete_private_string(source as usize);
    ctx.delete_private_string(flags as usize);
}

/// Tests for a match and records its capture extents.
pub(crate) fn test(ctx: &mut Context, regex: *const u8, subject: *const u8, pos_id: u32) -> i32 {
    let Some(text) = self::subject(ctx, subject, "RegExp subject", pos_id) else {
        return 0;
    };
    find_and_record(ctx, regex, text, pos_id)
        .map(|found| i32::from(found.is_some()))
        .unwrap_or(0)
}

/// Returns a RegExp's source string handle.
pub(crate) fn source(ctx: &mut Context, regex: *const u8, pos_id: u32) -> *mut u8 {
    if matcher(ctx, regex, pos_id).is_none() {
        return std::ptr::null_mut();
    }
    // SAFETY: a registered live RegExp handle has this payload layout.
    let stored = unsafe { (*(regex as *const RegexHeader)).source };
    // SAFETY: the live header owns this string; allocation does not collect.
    let bytes = unsafe { ctx.str_view(stored) };
    ctx.alloc_str(bytes, pos_id)
}

/// Returns a RegExp's canonical flags string handle.
pub(crate) fn flags(ctx: &mut Context, regex: *const u8, pos_id: u32) -> *mut u8 {
    if matcher(ctx, regex, pos_id).is_none() {
        return std::ptr::null_mut();
    }
    // SAFETY: a registered live RegExp handle has this payload layout.
    let stored = unsafe { (*(regex as *const RegexHeader)).flags };
    // SAFETY: the live header owns this string; allocation does not collect.
    let bytes = unsafe { ctx.str_view(stored) };
    ctx.alloc_str(bytes, pos_id)
}

/// Tests the canonical flag bytes without allocation.
pub(crate) fn has_flag(ctx: &mut Context, regex: *const u8, flag: u8, pos_id: u32) -> i32 {
    if matcher(ctx, regex, pos_id).is_none() {
        return 0;
    }
    // SAFETY: the registered live header owns this string.
    let flags = unsafe { (*(regex as *const RegexHeader)).flags };
    if flags.is_null() {
        return 0;
    }
    // SAFETY: flags returned a live string handle.
    i32::from(unsafe { ctx.str_bytes(flags) }.contains(&flag))
}

/// Joins the existing source and flag renderings with slash delimiters.
pub(crate) fn to_string(ctx: &mut Context, regex: *const u8, pos_id: u32) -> *mut u8 {
    if matcher(ctx, regex, pos_id).is_none() {
        return std::ptr::null_mut();
    }
    // SAFETY: the registered live header owns both private strings.
    let (source, flags) = unsafe {
        let header = &*(regex as *const RegexHeader);
        (header.source, header.flags)
    };
    let mut result = vec![b'/'];
    // SAFETY: source and flags returned live string handles.
    unsafe {
        result.extend_from_slice(ctx.str_bytes(source));
        result.push(b'/');
        result.extend_from_slice(ctx.str_bytes(flags));
    }
    ctx.alloc_str(&result, pos_id)
}

/// Returns the first match's UTF-8 byte offset, or -1.
pub(crate) fn search(ctx: &mut Context, subject: *const u8, regex: *const u8, pos_id: u32) -> i32 {
    let Some(text) = self::subject(ctx, subject, "RegExp subject", pos_id) else {
        return -1;
    };
    find_and_record(ctx, regex, text, pos_id)
        .map(|found| found.map_or(-1, |found| found.range.start as i32))
        .unwrap_or(-1)
}

fn append_regex_replacement(
    out: &mut Vec<u8>,
    source: &[u8],
    found: &CaptureMatch,
    replacement: &[u8],
) {
    crate::strops::append_replacement(
        out,
        source,
        found.range.start,
        found.range.end,
        replacement,
        found.captures.len(),
        !found.named.is_empty(),
        |index| found.group(index),
        |name| found.named.get(name).cloned().flatten(),
    );
}

/// Replaces the first regex match, or every match for a global RegExp,
/// with the shared ECMA substituter.
pub(crate) fn replace(
    ctx: &mut Context,
    subject: *const u8,
    regex: *const u8,
    replacement: *const u8,
    pos_id: u32,
) -> *mut u8 {
    let Some((_, global)) = matcher(ctx, regex, pos_id) else {
        return std::ptr::null_mut();
    };
    if global {
        return replace_all(ctx, subject, regex, replacement, pos_id);
    }
    let Some(text) = self::subject(ctx, subject, "RegExp subject", pos_id) else {
        return std::ptr::null_mut();
    };
    let Some(replacement) = self::subject(ctx, replacement, "RegExp replacement", pos_id) else {
        return std::ptr::null_mut();
    };
    let Some(found) = find_and_record(ctx, regex, text, pos_id) else {
        return std::ptr::null_mut();
    };
    let mut out: Vec<u8> = Vec::new();
    if let Some(found) = found {
        out.extend_from_slice(&text.as_bytes()[..found.range.start]);
        append_regex_replacement(&mut out, text.as_bytes(), &found, replacement.as_bytes());
        out.extend_from_slice(&text.as_bytes()[found.range.end..]);
    } else {
        out.extend_from_slice(text.as_bytes());
    }
    ctx.alloc_str(&out, pos_id)
}

fn next_code_point(text: &str, at: usize) -> usize {
    text[at..]
        .chars()
        .next()
        .map_or(text.len(), |ch| at + ch.len_utf8())
}

/// Replaces all matches; every individual search is budgeted and an
/// empty match advances by one Unicode scalar without consuming it.
pub(crate) fn replace_all(
    ctx: &mut Context,
    subject: *const u8,
    regex: *const u8,
    replacement: *const u8,
    pos_id: u32,
) -> *mut u8 {
    let Some(text) = self::subject(ctx, subject, "RegExp subject", pos_id) else {
        return std::ptr::null_mut();
    };
    let Some(replacement) = self::subject(ctx, replacement, "RegExp replacement", pos_id) else {
        return std::ptr::null_mut();
    };
    let Some((compiled, global)) = matcher(ctx, regex, pos_id) else {
        return std::ptr::null_mut();
    };
    if !global {
        trap_regex(
            ctx,
            "string.replaceAll with a RegExp requires the `g` flag",
            pos_id,
        );
        return std::ptr::null_mut();
    }
    let mut out: Vec<u8> = Vec::new();
    let mut emitted = 0usize;
    let mut search_at = 0usize;
    let mut last = None;
    loop {
        let Some(found) = budgeted_find(ctx, &compiled, text, search_at, pos_id) else {
            return std::ptr::null_mut();
        };
        let Some(found) = found else {
            break;
        };
        out.extend_from_slice(&text.as_bytes()[emitted..found.range.start]);
        append_regex_replacement(&mut out, text.as_bytes(), &found, replacement.as_bytes());
        emitted = found.range.end;
        let empty = found.range.start == found.range.end;
        search_at = if empty {
            if found.range.end == text.len() {
                last = Some(found);
                break;
            }
            next_code_point(text, found.range.end)
        } else {
            found.range.end
        };
        last = Some(found);
    }
    out.extend_from_slice(&text.as_bytes()[emitted..]);
    ctx.regex_store().record(regex, last);
    ctx.alloc_str(&out, pos_id)
}

fn push_string(ctx: &mut Context, array: *mut u8, bytes: &[u8], pos_id: u32) -> bool {
    let string = ctx.alloc_str(bytes, pos_id);
    if string.is_null() {
        return false;
    }
    let word = string as u64;
    // SAFETY: `array` is an 8-byte-element string array allocated below.
    unsafe { ctx.array_push(array, (&word as *const u64).cast(), pos_id) >= 0 }
}

/// Splits on regex matches and reinjects captures. An unmatched capture
/// is represented by the empty string because the language has no
/// `undefined` element value.
pub(crate) fn split(
    ctx: &mut Context,
    subject: *const u8,
    regex: *const u8,
    limit: i32,
    pos_id: u32,
) -> *mut u8 {
    let Some(text) = self::subject(ctx, subject, "RegExp subject", pos_id) else {
        return std::ptr::null_mut();
    };
    let Some((compiled, _)) = matcher(ctx, regex, pos_id) else {
        return std::ptr::null_mut();
    };
    // compiler.md §344 rule 5: an array of strings can hold a handle.
    let array = ctx.array_new_of(8, crate::context::ArrayElements::CanHoldHandle, pos_id);
    if array.is_null() {
        return std::ptr::null_mut();
    }
    let mut remaining = limit as u32;
    if remaining == 0 {
        return array;
    }
    if text.is_empty() {
        let Some(found) = budgeted_find(ctx, &compiled, text, 0, pos_id) else {
            return std::ptr::null_mut();
        };
        ctx.regex_store().record(regex, found.clone());
        if found.is_none() && !push_string(ctx, array, b"", pos_id) {
            return std::ptr::null_mut();
        }
        return array;
    }

    let mut previous_end = 0usize;
    let mut search_at = 0usize;
    let mut last = None;
    while search_at < text.len() {
        let Some(found) = budgeted_find(ctx, &compiled, text, search_at, pos_id) else {
            return std::ptr::null_mut();
        };
        let Some(found) = found else {
            break;
        };
        if found.range.start == text.len() && found.range.start == found.range.end {
            break;
        }
        if found.range.start == previous_end && found.range.start == found.range.end {
            search_at = next_code_point(text, search_at);
            continue;
        }
        if !push_string(
            ctx,
            array,
            &text.as_bytes()[previous_end..found.range.start],
            pos_id,
        ) {
            return std::ptr::null_mut();
        }
        remaining -= 1;
        if remaining == 0 {
            ctx.regex_store().record(regex, Some(found));
            return array;
        }
        for capture in &found.captures {
            let bytes = capture
                .as_ref()
                .map_or(&[][..], |range| &text.as_bytes()[range.clone()]);
            if !push_string(ctx, array, bytes, pos_id) {
                return std::ptr::null_mut();
            }
            remaining -= 1;
            if remaining == 0 {
                ctx.regex_store().record(regex, Some(found));
                return array;
            }
        }
        previous_end = found.range.end;
        search_at = previous_end;
        last = Some(found);
    }
    if !push_string(ctx, array, &text.as_bytes()[previous_end..], pos_id) {
        return std::ptr::null_mut();
    }
    ctx.regex_store().record(regex, last);
    array
}

/// Returns one recorded capture boundary, or -1.
pub(crate) fn match_boundary(
    ctx: &mut Context,
    regex: *const u8,
    group: i32,
    end: bool,
    pos_id: u32,
) -> i32 {
    if matcher(ctx, regex, pos_id).is_none() {
        return -1;
    }
    if group < 0 {
        return -1;
    }
    let Some(value) = ctx.regex_store().values.get(&(regex as usize)) else {
        return -1;
    };
    let Some(found) = &value.last_match else {
        return -1;
    };
    found.group(group as usize).map_or(-1, |range| {
        if end {
            range.end as i32
        } else {
            range.start as i32
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Cost: zero intern-table scans for 100 regex frees and renderings,
    // independent of the 1,000 interned literals, in both allocation tiers.
    #[test]
    fn private_strings_do_not_scan_literal_interns() {
        for mut ctx in [Context::new(), Context::new_releasing()] {
            let literals: Vec<String> = (0..1000).map(|i| format!("literal{i}")).collect();
            for text in &literals {
                // SAFETY: the backing strings remain live throughout the test.
                unsafe { ctx.intern_literal(text.as_ptr(), text.len(), 0) };
            }
            let before = ctx
                .stats
                .string_intern_scans
                .load(std::sync::atomic::Ordering::SeqCst);
            for _ in 0..100 {
                let r = regex(&mut ctx, "x", "g");
                assert!(!to_string(&mut ctx, r, 0).is_null());
                ctx.free_value(r as usize, 0);
            }
            assert_eq!(
                ctx.stats
                    .string_intern_scans
                    .load(std::sync::atomic::Ordering::SeqCst),
                before
            );
            assert!(!ctx.trapped());
        }
    }

    fn string(ctx: &mut Context, text: &str) -> *mut u8 {
        ctx.alloc_str(text.as_bytes(), 0)
    }

    fn regex(ctx: &mut Context, pattern: &str, flags: &str) -> *mut u8 {
        let pattern = string(ctx, pattern);
        let flags = string(ctx, flags);
        new(ctx, pattern, flags, 0)
    }

    fn replace_text(
        ctx: &mut Context,
        subject: &str,
        pattern: &str,
        flags: &str,
        replacement: &str,
    ) -> Vec<u8> {
        let regex = regex(ctx, pattern, flags);
        let subject = string(ctx, subject);
        let replacement = string(ctx, replacement);
        let result = replace(ctx, subject, regex, replacement, 0);
        assert!(!result.is_null());
        // SAFETY: `replace` returned a live string owned by `ctx`.
        unsafe { ctx.str_bytes(result).to_vec() }
    }

    fn split_text(ctx: &mut Context, subject: &str, pattern: &str) -> Vec<Vec<u8>> {
        let regex = regex(ctx, pattern, "");
        let subject = string(ctx, subject);
        let result = split(ctx, subject, regex, -1, 0);
        assert!(!result.is_null());
        // SAFETY: `split` returned a live array of live string handles.
        unsafe {
            let words = std::slice::from_raw_parts(
                ctx.array_data(result).cast::<u64>(),
                ctx.array_len(result) as usize,
            );
            words
                .iter()
                .map(|word| ctx.str_bytes(*word as *const u8).to_vec())
                .collect()
        }
    }

    #[test]
    fn explicit_free_releases_three_requests_and_keeps_the_cache() {
        for mut ctx in [Context::new(), Context::new_releasing()] {
            let pattern = string(&mut ctx, "abc");
            let flags = string(&mut ctx, "i");
            let count = ctx.live_count();
            let bytes = ctx.requested_bytes();
            for _ in 0..3 {
                let handle = new(&mut ctx, pattern, flags, 0);
                assert_eq!(ctx.live_count(), count + 3);
                assert_eq!(ctx.requested_bytes(), bytes + 16 + 8 + 3 + 8 + 1);
                ctx.free_value(handle as usize, 0);
                assert_eq!(ctx.live_count(), count);
                assert_eq!(ctx.requested_bytes(), bytes);
                assert!(ctx.regex_store().values.is_empty());
                assert!(ctx
                    .regex_store()
                    .compiled
                    .contains_key(&("abc".into(), "i".into())));
                assert_eq!(ctx.regex_store().compilations, 1);
            }
        }
    }

    #[test]
    fn metadata_copies_survive_explicit_free() {
        for mut ctx in [Context::new(), Context::new_releasing()] {
            let handle = regex(&mut ctx, "abc", "ig");
            let source = source(&mut ctx, handle, 0);
            let flags = flags(&mut ctx, handle, 0);
            ctx.free_value(handle as usize, 0);
            assert!(ctx.is_live(source as usize));
            assert!(ctx.is_live(flags as usize));
            // SAFETY: both copies remain live after the regex free.
            unsafe {
                assert_eq!(ctx.str_bytes(source), b"abc");
                assert_eq!(ctx.str_bytes(flags), b"gi");
            }
        }
    }

    #[test]
    fn literal_free_keeps_all_blocks_and_match_state() {
        for mut ctx in [Context::new(), Context::new_releasing()] {
            assert!(ctx.set_freed_handle_diagnostics(true, 0, usize::MAX));
            let pattern = string(&mut ctx, "abc");
            let flags = string(&mut ctx, "i");
            // SAFETY: the Context and both input strings are live.
            let handle =
                unsafe { crate::ffi::subscript_rt_regex_literal(&mut *ctx, pattern, flags, 0) };
            let subject = string(&mut ctx, "ABC");
            let count = ctx.live_count();
            let bytes = ctx.requested_bytes();
            for _ in 0..2 {
                ctx.free_value(handle as usize, 0);
                assert_eq!(ctx.live_count(), count);
                assert_eq!(ctx.requested_bytes(), bytes);
                assert!(!ctx.trapped());
                assert_eq!(test(&mut ctx, handle, subject, 0), 1);
            }
        }
    }

    #[test]
    fn second_free_has_the_object_diagnostic() {
        let mut ctx = Context::new();
        assert!(ctx.set_freed_handle_diagnostics(true, 0, usize::MAX));
        let handle = regex(&mut ctx, "abc", "");
        ctx.free_value(handle as usize, 0);
        ctx.free_value(handle as usize, 42);
        let actual = ctx
            .trap_record()
            .map(|r| (r.kind, r.message.clone(), r.pos_id));
        ctx.clear_trap();
        let object = ctx.alloc(16, 900, 0);
        ctx.free_value(object as usize, 0);
        ctx.free_value(object as usize, 42);
        assert_eq!(
            actual,
            ctx.trap_record()
                .map(|r| (r.kind, r.message.clone(), r.pos_id))
        );
        assert_eq!(actual.map(|r| r.0), Some(TrapKind::DoubleDelete));
    }

    #[test]
    fn compiled_patterns_are_cached_but_match_state_is_per_handle() {
        let mut ctx = Context::new();
        let pattern = string(&mut ctx, "(a)");
        let flags = string(&mut ctx, "");
        let first = new(&mut ctx, pattern, flags, 0);
        let second = new(&mut ctx, pattern, flags, 0);
        assert!(!first.is_null() && !second.is_null());
        assert_eq!(ctx.regex_store().compilations, 1);
        let subject = string(&mut ctx, "ba");
        assert_eq!(test(&mut ctx, first, subject, 0), 1);
        assert_eq!(match_boundary(&mut ctx, first, 1, false, 0), 1);
        assert_eq!(match_boundary(&mut ctx, second, 1, false, 0), -1);
    }

    #[test]
    fn collection_reclaims_handle_state_but_retains_compiled_patterns() {
        for (tier, mut ctx) in [("dev", Context::new()), ("ship", Context::new_releasing())] {
            let handle = regex(&mut ctx, "(a)", "");
            let subject = string(&mut ctx, "ba");
            assert_eq!(test(&mut ctx, handle, subject, 0), 1, "{tier}");
            assert_eq!(ctx.regex_store().values.len(), 1, "{tier}");
            assert_eq!(ctx.regex_store().compilations, 1, "{tier}");

            let mut root = handle as usize;
            let root_ptr = &mut root as *mut usize;
            unsafe {
                // SAFETY: the root storage stays valid through the last collection in this scope (section 263).
                ctx.root_add(root_ptr as usize, 1)
            };
            ctx.collect();
            assert!(ctx.is_live(handle as usize), "{tier}");
            assert_eq!(ctx.regex_store().values.len(), 1, "{tier}");
            assert_eq!(match_boundary(&mut ctx, handle, 1, false, 0), 1, "{tier}");

            // SAFETY: `root` remains live and registered for this test.
            unsafe { root_ptr.write(0) };
            ctx.collect();
            assert!(!ctx.is_live(handle as usize), "{tier}");
            assert!(ctx.regex_store().values.is_empty(), "{tier}");
            assert_eq!(ctx.regex_store().compilations, 1, "{tier}");

            let replacement = regex(&mut ctx, "(a)", "");
            assert!(!replacement.is_null(), "{tier}");
            assert_eq!(ctx.regex_store().compilations, 1, "{tier}");
            assert_eq!(ctx.regex_store().values.len(), 1, "{tier}");
            ctx.delete(replacement as usize, 0);
            assert!(ctx.regex_store().values.is_empty(), "{tier}");
        }
    }

    #[test]
    fn metadata_and_match_boundaries_check_handle_liveness() {
        let mut ctx = Context::new();
        assert!(ctx.set_freed_handle_diagnostics(true, 0, usize::MAX));
        let deleted = regex(&mut ctx, "a", "");
        ctx.delete(deleted as usize, 0);

        assert!(source(&mut ctx, deleted, 11).is_null());
        assert_eq!(
            ctx.trap_record()
                .map(|record| (record.kind, record.message.as_str(), record.pos_id)),
            Some((TrapKind::UseAfterDelete, "use of a deleted allocation", 11))
        );
        ctx.clear_trap();

        assert!(flags(&mut ctx, deleted, 12).is_null());
        assert_eq!(
            ctx.trap_record()
                .map(|record| (record.kind, record.message.as_str(), record.pos_id)),
            Some((TrapKind::UseAfterDelete, "use of a deleted allocation", 12))
        );
        ctx.clear_trap();

        let collected = regex(&mut ctx, "(a)", "");
        let subject = string(&mut ctx, "ba");
        assert_eq!(test(&mut ctx, collected, subject, 0), 1);
        ctx.collect();
        assert_eq!(match_boundary(&mut ctx, collected, 1, false, 13), -1);
        assert_eq!(
            ctx.trap_record()
                .map(|record| (record.kind, record.message.as_str(), record.pos_id)),
            Some((TrapKind::UseAfterDelete, "use of a deleted allocation", 13))
        );
    }

    #[test]
    fn replacement_uses_all_ecma_substitution_forms() {
        let mut ctx = Context::new();
        let pattern = string(&mut ctx, "(?<word>a)(b)?");
        let flags = string(&mut ctx, "");
        let regex = new(&mut ctx, pattern, flags, 0);
        let subject = string(&mut ctx, "xabz");
        let replacement = string(
            &mut ctx,
            "[$$][$&][$`][$'][$1][$2][$01][$10][$99][$<word>][$<missing>]",
        );
        let result = replace(&mut ctx, subject, regex, replacement, 0);
        // SAFETY: result is a live string returned by `replace`.
        assert_eq!(
            unsafe { ctx.str_bytes(result) },
            b"x[$][ab][x][z][a][b][a][a0][$99][a][]z"
        );

        let digits = string(&mut ctx, r"\d+");
        let global = string(&mut ctx, "g");
        let regex = new(&mut ctx, digits, global, 0);
        let subject = string(&mut ctx, "a1 b22");
        let replacement = string(&mut ctx, "#");
        let result = replace(&mut ctx, subject, regex, replacement, 0);
        // SAFETY: result is a live string returned by `replace`.
        assert_eq!(unsafe { ctx.str_bytes(result) }, b"a# b#");
    }

    #[test]
    fn repeated_matching_preserves_whole_subject_context_and_byte_offsets() {
        let mut ctx = Context::new();
        assert_eq!(replace_text(&mut ctx, "XXX", r"(?<=X)X", "g", "Z"), b"XZZ");
        assert_eq!(replace_text(&mut ctx, "XXX", r"^X", "g", "Z"), b"ZXX");
        assert_eq!(
            replace_text(&mut ctx, "ab cd", r"\b[a-z]", "g", "Z"),
            b"Zb Zd"
        );
        assert_eq!(
            replace_text(&mut ctx, "abc", r"ab|(?<=ab)c", "g", "Z"),
            b"ZZ"
        );
        assert_eq!(replace_text(&mut ctx, "XX", r"(?<=X)", "g", "-"), b"X-X-");

        let pattern = string(&mut ctx, "X");
        let flags = string(&mut ctx, "g");
        let regex = new(&mut ctx, pattern, flags, 0);
        let subject = string(&mut ctx, "éXX");
        let replacement = string(&mut ctx, "Z");
        let result = replace_all(&mut ctx, subject, regex, replacement, 0);
        assert!(!result.is_null());
        // SAFETY: `replace_all` returned a live string owned by `ctx`.
        assert_eq!(unsafe { ctx.str_bytes(result) }, "éZZ".as_bytes());
        assert_eq!(match_boundary(&mut ctx, regex, 0, false, 0), 3);
        assert_eq!(match_boundary(&mut ctx, regex, 0, true, 0), 4);
    }

    #[test]
    fn repeated_split_preserves_whole_subject_context() {
        let mut ctx = Context::new();
        assert_eq!(
            split_text(&mut ctx, "XXX", r"(?<=X)X"),
            [b"X".as_slice(), b"", b""]
        );
        assert_eq!(split_text(&mut ctx, "XXX", r"^X"), [b"".as_slice(), b"XX"]);
        assert_eq!(
            split_text(&mut ctx, "ab cd", r"\b"),
            [b"ab".as_slice(), b" ", b"cd"]
        );
        assert_eq!(
            split_text(&mut ctx, "abc", r"ab|(?<=ab)c"),
            [b"".as_slice(), b"", b""]
        );
        assert_eq!(
            split_text(&mut ctx, "XX", r"(?<=X)"),
            [b"X".as_slice(), b"X"]
        );
    }

    #[test]
    fn source_uses_ecma_pattern_rendering() {
        let mut ctx = Context::new();
        let flags = string(&mut ctx, "");
        for (pattern_text, expected) in [
            ("", "(?:)"),
            ("/", "\\/"),
            ("\\/", "\\/"),
            ("[/]", "[/]"),
            ("a[/]b", "a[/]b"),
            ("[]/]/", "[]\\/]\\/"),
            ("[]/", "[]\\/"),
            ("[^]/", "[^]\\/"),
            (r"[\]/]", r"[\]/]"),
            ("\n\r\u{2028}\u{2029}", "\\n\\r\\u2028\\u2029"),
        ] {
            let pattern = string(&mut ctx, pattern_text);
            let regex = new(&mut ctx, pattern, flags, 0);
            let rendered = source(&mut ctx, regex, 0);
            // SAFETY: `source` returns a live string owned by `ctx`.
            assert_eq!(unsafe { ctx.str_bytes(rendered) }, expected.as_bytes());
        }
    }

    #[test]
    fn budget_exhaustion_is_not_flattened_into_a_miss() {
        let mut ctx = Context::new();
        ctx.set_regex_budget(100);
        let pattern = string(&mut ctx, "(a+)+$");
        let flags = string(&mut ctx, "");
        let regex = new(&mut ctx, pattern, flags, 0);
        let subject = string(&mut ctx, "aaaaaaaaaaaaaaaaaaaaaaaaab");
        assert_eq!(test(&mut ctx, regex, subject, 7), 0);
        assert_eq!(
            ctx.trap_record().map(|record| record.kind),
            Some(TrapKind::RegexBudget)
        );
    }

    #[test]
    fn replace_all_traps_when_a_later_search_exhausts_its_budget() {
        let mut ctx = Context::new();
        ctx.set_regex_budget(100);
        let regex = regex(&mut ctx, r"b|(a+)+$", "g");
        let subject_text = format!("bb{}!", "a".repeat(128));
        let (compiled, _) = matcher(&mut ctx, regex, 0).expect("registered regex");
        assert!(matches!(
            find_from(&compiled, &subject_text, 0, ctx.regex_budget()),
            Ok(Some(found)) if found.range == (0..1)
        ));
        assert!(matches!(
            find_from(&compiled, &subject_text, 1, ctx.regex_budget()),
            Ok(Some(found)) if found.range == (1..2)
        ));
        assert!(matches!(
            find_from(&compiled, &subject_text, 2, ctx.regex_budget()),
            Err(regress::BudgetExhausted)
        ));

        let subject = string(&mut ctx, &subject_text);
        let replacement = string(&mut ctx, "Z");
        let result = replace_all(&mut ctx, subject, regex, replacement, 9);
        assert!(
            result.is_null(),
            "must not return a partially replaced string"
        );
        assert_eq!(
            ctx.trap_record().map(|record| record.kind),
            Some(TrapKind::RegexBudget)
        );
    }
}
