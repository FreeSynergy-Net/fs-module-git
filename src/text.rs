//! Bounded text values that are never cut: over the bound, or with a control or format character, the constructor refuses.
//!
//! Pattern: Value object (valid on construction; the text is compared as exact bytes).

use crate::refusal::ValueRefusal;

/// The bytes a text value may have (a subject line, a name, an e-mail, a workflow name).
pub const MAX_TEXT_BYTES: usize = 1024;

/// A character that never belongs in a name or a subject: a control character (Cc) or an invisible format character (Cf: bidi
/// controls, zero width, soft hyphen, the byte order mark, tag characters, ...). The list is the Unicode general category Cf of version 15.1
/// written out (no table crate); a test pins the ranges (Advisor1+Advisor4 M2). Refused, never masked or cut (Advisor4 G2).
#[must_use]
pub fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{0600}'..='\u{0605}'
                | '\u{061C}'
                | '\u{06DD}'
                | '\u{070F}'
                | '\u{0890}'..='\u{0891}'
                | '\u{08E2}'
                | '\u{180E}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2064}'
                | '\u{2066}'..='\u{206F}'
                | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{110BD}'
                | '\u{110CD}'
                | '\u{13430}'..='\u{1343F}'
                | '\u{1BCA0}'..='\u{1BCA3}'
                | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0001}'
                | '\u{E0020}'..='\u{E007F}'
        )
}

/// A one-line text: not empty, at most [`MAX_TEXT_BYTES`], no hidden character.
///
/// # Errors
/// [`ValueRefusal::Empty`], [`ValueRefusal::TooLong`], [`ValueRefusal::HiddenCharacter`].
pub(crate) fn line(text: &str) -> Result<String, ValueRefusal> {
    if text.is_empty() {
        return Err(ValueRefusal::Empty);
    }
    if text.len() > MAX_TEXT_BYTES {
        return Err(ValueRefusal::TooLong);
    }
    // U+2028 and U+2029 (Zl, Zp: not Cf) end a line in many viewers and pass a one-line text otherwise: refused here, not in `is_hidden`
    if text
        .chars()
        .any(|c| is_hidden(c) || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        return Err(ValueRefusal::HiddenCharacter);
    }
    Ok(text.to_owned())
}

/// The first line of a commit message as it may be shown: `Subject::new` refuses a text that is not one clean line.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Subject(String);

impl Subject {
    /// # Errors
    /// As [`line`]: empty, too long, or with a control or format character (a newline too).
    pub fn new(text: &str) -> Result<Self, ValueRefusal> {
        line(text).map(Self)
    }

    /// The exact text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
