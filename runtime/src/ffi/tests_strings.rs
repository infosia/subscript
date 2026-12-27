//! Tests the C ABI string operations, UTF-8 boundaries, and direct result writers.
use super::*;
use crate::context::Context;
use crate::trap::TrapKind;

#[test]
fn ffi_string_round_trip() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    static LIT: &[u8] = b"alpha-beta";
    // SAFETY: valid context; literal data is 'static.
    unsafe {
        let s = subscript_rt_str_lit(p, LIT.as_ptr(), LIT.len() as u64, 0);
        assert_eq!(subscript_rt_str_len(p, s), 10);
        let tail = subscript_rt_str_slice(p, s, 6, 10, 0);
        let lit_beta = subscript_rt_str_lit(p, b"beta".as_ptr(), 4, 0);
        assert_eq!(subscript_rt_str_eq(p, tail, lit_beta), 1);
        assert_eq!(subscript_rt_str_eq(p, s, lit_beta), 0);
        let empty = subscript_rt_str_slice(p, s, -2, 3, 0);
        assert_eq!(ctx.str_bytes(empty), b"");
        let joined = subscript_rt_str_concat(p, s, lit_beta, 0);
        assert_eq!(ctx.str_bytes(joined), b"alpha-betabeta");
    }
}

#[test]
fn ffi_concat_direct_writer_matches_the_vec_reference_path() {
    for (left, right) in [
        (&b"left"[..], &b"right"[..]),
        (&b""[..], &b"right"[..]),
        ("é".as_bytes(), "中".as_bytes()),
    ] {
        let mut expected = left.to_vec();
        expected.extend_from_slice(right);
        let mut ctx = Context::new();
        let p: *mut Context = &mut *ctx;
        let left_handle = ctx.alloc_str(left, 0);
        let right_handle = ctx.alloc_str(right, 0);
        // SAFETY: the Context and both input strings stay live.
        let result = unsafe { subscript_rt_str_concat(p, left_handle, right_handle, 0) };
        // SAFETY: `result` is a live string in this Context.
        unsafe { assert_eq!(ctx.str_bytes(result), expected) };
    }
}

#[test]
fn ffi_slice_off_utf8_boundary_traps() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    // SAFETY: valid context and 'static literal.
    unsafe {
        let s = subscript_rt_str_lit(p, "héllo".as_bytes().as_ptr(), 6, 0);
        let out = subscript_rt_str_slice(p, s, 0, 2, 42);
        assert!(out.is_null());
    }
    let r = ctx.trap_record().expect("trap");
    assert_eq!(r.kind, TrapKind::StringSlice);
    assert_eq!(r.pos_id, 42);
}

#[test]
fn ffi_str_search_predicates() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    static S: &[u8] = b"hello world";
    // SAFETY: valid context; literal data is 'static.
    unsafe {
        let s = subscript_rt_str_lit(p, S.as_ptr(), S.len() as u64, 0);
        let o = subscript_rt_str_lit(p, b"o".as_ptr(), 1, 0);
        let empty = subscript_rt_str_lit(p, b"".as_ptr(), 0, 0);
        let world = subscript_rt_str_lit(p, b"world".as_ptr(), 5, 0);
        assert_eq!(subscript_rt_str_index_of(p, s, o, 0), 4);
        assert_eq!(subscript_rt_str_index_of(p, s, o, 5), 7);
        assert_eq!(subscript_rt_str_index_of(p, s, o, -3), 4);
        assert_eq!(subscript_rt_str_index_of(p, s, o, 99), -1);
        assert_eq!(subscript_rt_str_index_of(p, s, empty, 99), 11);
        assert_eq!(subscript_rt_str_last_index_of(p, s, o, i32::MAX), 7);
        assert_eq!(subscript_rt_str_last_index_of(p, s, empty, i32::MAX), 11);
        assert_eq!(subscript_rt_str_includes(p, s, world, 0), 1);
        assert_eq!(subscript_rt_str_includes(p, s, world, 7), 0);
        assert_eq!(subscript_rt_str_includes(p, s, empty, 0), 1);
        assert_eq!(subscript_rt_str_starts_with(p, s, world, 0), 0);
        assert_eq!(subscript_rt_str_starts_with(p, s, world, 6), 1);
        assert_eq!(subscript_rt_str_ends_with(p, s, world, i32::MAX), 1);
        assert_eq!(subscript_rt_str_ends_with(p, s, world, 6), 0);
        assert_eq!(subscript_rt_str_char_code_at(p, s, 0, 0), 104);
    }
    // The predicates never trap.
    assert!(ctx.trap_record().is_none());
}

#[test]
fn ffi_str_char_code_at_out_of_range_traps() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    // SAFETY: valid context; literal data is 'static.
    unsafe {
        let s = subscript_rt_str_lit(p, b"abc".as_ptr(), 3, 0);
        assert_eq!(subscript_rt_str_char_code_at(p, s, 3, 17), 0);
    }
    let r = ctx.trap_record().expect("trap");
    assert_eq!(r.kind, TrapKind::StrRange);
    assert_eq!(r.pos_id, 17);
    assert!(r.message.contains("charCodeAt(3)"));
}

#[test]
fn ffi_q27_string_ranges_code_points_and_concat() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    static TEXT: &[u8] = "héllo".as_bytes();
    // SAFETY: valid context, static literal bytes, and live handles.
    unsafe {
        let s = subscript_rt_str_lit(p, TEXT.as_ptr(), TEXT.len() as u64, 0);
        let mut roots = [s];
        subscript_rt_shadow_push(p, roots.as_mut_ptr().cast(), roots.len() as u64);
        let reversed = subscript_rt_str_substring(p, s, 4, -2, 0);
        assert_eq!(ctx.str_bytes(reversed), "hél".as_bytes());
        let tail = subscript_rt_str_substr(p, s, -3, i32::MAX, 0);
        assert_eq!(ctx.str_bytes(tail), b"llo");
        let empty = subscript_rt_str_substr(p, s, 3, 0, 0);
        assert_eq!(ctx.str_bytes(empty), b"");
        let multibyte = subscript_rt_str_char_at(p, s, 1, 0);
        assert_eq!(ctx.str_bytes(multibyte), "é".as_bytes());
        let out_of_range = subscript_rt_str_char_at(p, s, 99, 0);
        assert_eq!(ctx.str_bytes(out_of_range), b"");
        assert_eq!(subscript_rt_str_code_point_at(p, s, 1, 0), 'é' as i32);
        let suffix = subscript_rt_str_lit(p, b"!".as_ptr(), 1, 0);
        let joined = subscript_rt_str_concat(p, s, suffix, 0);
        assert_eq!(ctx.str_bytes(joined), "héllo!".as_bytes());
        subscript_rt_shadow_pop(p);
    }
    assert!(ctx.trap_record().is_none());
}

#[test]
fn ffi_q27_string_code_point_boundary_and_range_traps() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    static TEXT: &[u8] = "é".as_bytes();
    // SAFETY: valid context, static literal bytes, and a live handle.
    unsafe {
        let s = subscript_rt_str_lit(p, TEXT.as_ptr(), TEXT.len() as u64, 0);
        assert!(subscript_rt_str_char_at(p, s, 1, 31).is_null());
    }
    let report = ctx.trap_record().expect("charAt boundary trap");
    assert_eq!(report.kind, TrapKind::StrRange);
    assert_eq!(report.pos_id, 31);

    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    // SAFETY: valid context, static literal bytes, and a live handle.
    unsafe {
        let s = subscript_rt_str_lit(p, TEXT.as_ptr(), TEXT.len() as u64, 0);
        assert_eq!(subscript_rt_str_code_point_at(p, s, 2, 32), 0);
    }
    let report = ctx.trap_record().expect("codePointAt range trap");
    assert_eq!(report.kind, TrapKind::StrRange);
    assert_eq!(report.pos_id, 32);
}

#[test]
fn ffi_str_split_builds_a_string_array_of_handles() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    static S: &[u8] = b",a,";
    // SAFETY: valid context; handles are live; elements are 8-byte
    // string handles read back through array_data.
    unsafe {
        let s = subscript_rt_str_lit(p, S.as_ptr(), S.len() as u64, 0);
        let comma = subscript_rt_str_lit(p, b",".as_ptr(), 1, 0);
        let arr = subscript_rt_str_split(p, s, comma, -1, 0);
        assert!(!arr.is_null());
        assert_eq!(subscript_rt_array_len(p, arr), 3);
        let data = subscript_rt_array_data(p, arr) as *const u64;
        let expected: [&[u8]; 3] = [b"", b"a", b""];
        for (i, want) in expected.iter().enumerate() {
            let h = data.add(i).read() as *const u8;
            assert_eq!(ctx.str_bytes(h), *want, "piece {i}");
        }
    }
    assert!(ctx.trap_record().is_none());
}

#[test]
fn ffi_str_split_empty_separator_uses_code_points() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    // SAFETY: valid context; literal data is 'static.
    unsafe {
        let s = subscript_rt_str_lit(p, b"ab".as_ptr(), 2, 0);
        let empty = subscript_rt_str_lit(p, b"".as_ptr(), 0, 0);
        let arr = subscript_rt_str_split(p, s, empty, -1, 23);
        assert!(!arr.is_null());
        assert_eq!(subscript_rt_array_len(p, arr), 2);
        let data = subscript_rt_array_data(p, arr) as *const u64;
        assert_eq!(ctx.str_bytes(data.read() as *const u8), b"a");
        assert_eq!(ctx.str_bytes(data.add(1).read() as *const u8), b"b");
    }
    assert!(ctx.trap_record().is_none());
}

#[test]
fn ffi_str_trim_family_and_case_allocate_fresh_strings() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    static S: &[u8] = "\u{3000}\u{FEFF}x\u{00A0}".as_bytes();
    // SAFETY: valid context; handles are live.
    unsafe {
        let s = subscript_rt_str_lit(p, S.as_ptr(), S.len() as u64, 0);
        let t = subscript_rt_str_trim(p, s, 0);
        assert_eq!(ctx.str_bytes(t), b"x");
        let ts = subscript_rt_str_trim_start(p, s, 0);
        assert_eq!(ctx.str_bytes(ts), "x\u{00A0}".as_bytes());
        let te = subscript_rt_str_trim_end(p, s, 0);
        assert_eq!(ctx.str_bytes(te), "\u{3000}\u{FEFF}x".as_bytes());
        let mixed_bytes = "ß ﬄ ΣΣς İ ı".as_bytes();
        let mixed = subscript_rt_str_lit(p, mixed_bytes.as_ptr(), mixed_bytes.len() as u64, 0);
        let up = subscript_rt_str_to_upper(p, mixed, 0);
        assert_eq!(ctx.str_bytes(up), "SS FFL ΣΣΣ İ I".as_bytes());
        let low = subscript_rt_str_to_lower(p, up, 0);
        assert_eq!(ctx.str_bytes(low), "ss ffl σσς i\u{0307} i".as_bytes());
        let dotted_i_bytes = "İ".as_bytes();
        let dotted_i =
            subscript_rt_str_lit(p, dotted_i_bytes.as_ptr(), dotted_i_bytes.len() as u64, 0);
        let dotted_i_low = subscript_rt_str_to_lower(p, dotted_i, 0);
        assert_eq!(ctx.str_bytes(dotted_i_low), "i\u{0307}".as_bytes());
        assert_eq!(subscript_rt_str_len(p, dotted_i_low), 3);
        // Fresh allocations, not the receiver handle.
        assert_ne!(te, s as *mut u8);
    }
    assert!(ctx.trap_record().is_none());
}

#[test]
fn ffi_str_repeat_and_negative_count_trap() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    // SAFETY: valid context; handles are live.
    unsafe {
        let s = subscript_rt_str_lit(p, b"ab".as_ptr(), 2, 0);
        let three = subscript_rt_str_repeat(p, s, 3, 0);
        assert_eq!(ctx.str_bytes(three), b"ababab");
        let zero = subscript_rt_str_repeat(p, s, 0, 0);
        assert_eq!(ctx.str_bytes(zero), b"");
        assert!(ctx.trap_record().is_none());
        assert!(subscript_rt_str_repeat(p, s, -1, 31).is_null());
    }
    let r = ctx.trap_record().expect("trap");
    assert_eq!(r.kind, TrapKind::StrRange);
    assert_eq!(r.pos_id, 31);
}

#[test]
fn ffi_str_pad_truncation_and_empty_pad_copy() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    // SAFETY: valid context; handles are live.
    unsafe {
        let s = subscript_rt_str_lit(p, b"ab".as_ptr(), 2, 0);
        let xy = subscript_rt_str_lit(p, b"xy".as_ptr(), 2, 0);
        // The pinned JS truncation rule: "ab" to 5 with "xy".
        let start = subscript_rt_str_pad_start(p, s, 5, xy, 0);
        assert_eq!(ctx.str_bytes(start), b"xyxab");
        let end = subscript_rt_str_pad_end(p, s, 5, xy, 0);
        assert_eq!(ctx.str_bytes(end), b"abxyx");
        // Already long enough: unchanged bytes, fresh allocation.
        let same = subscript_rt_str_pad_start(p, s, 2, xy, 0);
        assert_eq!(ctx.str_bytes(same), b"ab");
        assert_ne!(same, s as *mut u8);
        let empty = subscript_rt_str_lit(p, b"".as_ptr(), 0, 0);
        for target in [-1, 1, 2, 4] {
            for result in [
                subscript_rt_str_pad_start(p, s, target, empty, 0),
                subscript_rt_str_pad_end(p, s, target, empty, 0),
            ] {
                assert!(!result.is_null());
                assert_eq!(ctx.str_bytes(result), b"ab");
                assert_ne!(result, s as *mut u8);
            }
        }
    }
    assert!(ctx.trap_record().is_none());
}

fn assert_direct_pad_matches_vec_reference(at_start: bool) {
    let cases: &[(&[u8], i32, &[u8])] = &[
        (b"ab", 9, b"xyz"),
        (b"", 5, b"ab"),
        (b"receiver", 3, b"xy"),
        (b"z", 7, "é".as_bytes()),
    ];
    for &(receiver, target, pad) in cases {
        let expected = crate::strops::pad(receiver, target, pad, at_start).expect("boundary cut");
        let mut ctx = Context::new();
        let p: *mut Context = &mut *ctx;
        let receiver_handle = ctx.alloc_str(receiver, 0);
        let pad_handle = ctx.alloc_str(pad, 0);
        // SAFETY: the Context and both input strings stay live.
        let result = unsafe {
            if at_start {
                subscript_rt_str_pad_start(p, receiver_handle, target, pad_handle, 0)
            } else {
                subscript_rt_str_pad_end(p, receiver_handle, target, pad_handle, 0)
            }
        };
        // SAFETY: `result` is a live string in this Context.
        unsafe { assert_eq!(ctx.str_bytes(result), expected) };
    }
}

#[test]
fn ffi_pad_cut_inside_a_sequence_traps_before_the_result_exists() {
    // Each trap case has a control of the same shape: the same receiver
    // and pad, with a target whose cut is on a boundary.
    // (target, pad, pad byte of the cut, padStart text, padEnd text)
    type PadCase<'a> = (i32, &'a [u8], Option<usize>, &'a str, &'a str);
    let a = "あ".as_bytes();
    let cases: &[PadCase] = &[
        (2, a, Some(1), "あA", "Aあ"),
        (4, a, None, "あA", "Aあ"),
        (3, a, Some(2), "", ""),
        (6, "あx".as_bytes(), Some(1), "", ""),
        (8, "あx".as_bytes(), None, "あxあA", "Aあxあ"),
        (4, "𠮷".as_bytes(), Some(3), "", ""),
        (5, "𠮷".as_bytes(), None, "𠮷A", "A𠮷"),
    ];
    for at_start in [true, false] {
        let method = if at_start { "padStart" } else { "padEnd" };
        for &(target, pad, cut, start_text, end_text) in cases {
            let mut ctx = Context::new();
            let p: *mut Context = &mut *ctx;
            let receiver_handle = ctx.alloc_str(b"A", 0);
            let pad_handle = ctx.alloc_str(pad, 0);
            let live = ctx.live_count();
            // SAFETY: the Context and both input strings stay live.
            let result = unsafe {
                if at_start {
                    subscript_rt_str_pad_start(p, receiver_handle, target, pad_handle, 7)
                } else {
                    subscript_rt_str_pad_end(p, receiver_handle, target, pad_handle, 7)
                }
            };
            match cut {
                Some(cut) => {
                    assert!(result.is_null(), "{method}({target})");
                    assert_eq!(ctx.live_count(), live, "{method}({target}) allocated");
                    let record = ctx.trap_record().expect("trap");
                    assert_eq!(record.kind, TrapKind::StringSlice);
                    assert_eq!(record.pos_id, 7);
                    assert_eq!(
                        record.message,
                        format!(
                            "{method}({target}): the cut is at pad byte {cut}, inside a UTF-8 sequence"
                        )
                    );
                }
                None => {
                    assert!(ctx.trap_record().is_none(), "{method}({target})");
                    let text = if at_start { start_text } else { end_text };
                    // SAFETY: `result` is a live string in this Context.
                    unsafe { assert_eq!(ctx.str_bytes(result), text.as_bytes()) };
                }
            }
        }
    }
}

#[test]
fn ffi_pad_start_direct_writer_matches_the_vec_reference_path() {
    assert_direct_pad_matches_vec_reference(true);
}

#[test]
fn ffi_pad_end_direct_writer_matches_the_vec_reference_path() {
    assert_direct_pad_matches_vec_reference(false);
}

#[test]
fn ffi_str_replace_first_all_and_empty_pattern() {
    let mut ctx = Context::new();
    let p: *mut Context = &mut *ctx;
    // SAFETY: valid context; handles are live.
    unsafe {
        let s = subscript_rt_str_lit(p, b"abcabc".as_ptr(), 6, 0);
        let bc = subscript_rt_str_lit(p, b"bc".as_ptr(), 2, 0);
        let x = subscript_rt_str_lit(p, b"X".as_ptr(), 1, 0);
        let first = subscript_rt_str_replace(p, s, bc, x, 0);
        assert_eq!(ctx.str_bytes(first), b"aXabc");
        let all = subscript_rt_str_replace_all(p, s, bc, x, 0);
        assert_eq!(ctx.str_bytes(all), b"aXaX");
        assert!(ctx.trap_record().is_none());
        let empty = subscript_rt_str_lit(p, b"".as_ptr(), 0, 0);
        // replace accepts an empty pattern (match at 0)...
        let prefixed = subscript_rt_str_replace(p, s, empty, x, 0);
        assert_eq!(ctx.str_bytes(prefixed), b"Xabcabc");
        assert!(ctx.trap_record().is_none());
        let inserted = subscript_rt_str_replace_all(p, s, empty, x, 41);
        assert_eq!(ctx.str_bytes(inserted), b"XaXbXcXaXbXcX");
    }
    assert!(ctx.trap_record().is_none());
}
