//! The hidden characters: every range of `is_hidden` is pinned at both ends and at both neighbours (tag condition N2), and a one-line text
//! refuses U+2028 and U+2029 (tag condition N1).
//!
//! Intended mutants: a range end moved by one (`every_range_is_pinned_at_both_ends_and_at_both_neighbours`); U+2028 or U+2029 left out of the
//! one-line check (`a_line_separator_is_refused_in_a_one_line_text`).

use fs_module_git::{Subject, ValueRefusal, is_hidden};

/// (first, last) of every range or single character of `is_hidden` (the Cf list of Unicode 15.1 written out, the control characters apart).
const RANGES: [(u32, u32); 22] = [
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
    (0x2028, 0x2029),
];

fn hidden(code: u32) -> bool {
    char::from_u32(code).is_some_and(is_hidden)
}

#[test]
fn every_range_is_pinned_at_both_ends_and_at_both_neighbours() {
    for (first, last) in RANGES.iter().copied().filter(|r| r.0 != 0x2028) {
        assert!(hidden(first), "first of {first:X}..{last:X}");
        assert!(hidden(last), "last of {first:X}..{last:X}");
        assert!(!hidden(first - 1), "before {first:X}");
        assert!(!hidden(last + 1), "after {last:X}");
    }
}

#[test]
fn a_line_separator_is_refused_in_a_one_line_text() {
    for text in ["a\u{2028}b", "a\u{2029}b"] {
        assert_eq!(Subject::new(text), Err(ValueRefusal::HiddenCharacter));
    }
    // not part of the Cf list: `is_hidden` itself stays the Cf list
    assert!(!hidden(0x2028) && !hidden(0x2029));
    assert!(Subject::new("a b").is_ok());
}
