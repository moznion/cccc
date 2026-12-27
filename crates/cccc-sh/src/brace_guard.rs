//! Works around an out-of-bounds read in the Bats grammar's C scanner.
//!
//! To recognize a `{1..3}` range, the scanner (shared with tree-sitter-bash)
//! passes the characters after `{` and after `..` to C's `isdigit`, which is
//! only defined for `unsigned char` values and `EOF`. glibc implements it as
//! an unchecked table lookup, so a character such as `{𜞌` reads far past the
//! table and can crash the process. Remove this module once the scanner checks
//! the range itself.

use std::borrow::Cow;

/// How far into a `{<digits>..<digits>` range the scanner may be.
#[derive(Clone, Copy)]
enum State {
    Outside,
    /// After `{<digits>`: the next character goes to `isdigit`.
    Start,
    /// After `{<digits>.`.
    Dot,
    /// After `{<digits>..<digits>`: the next character goes to `isdigit`.
    End,
}

/// Replace every character the scanner would pass to `isdigit` out of range
/// with filler of the same byte length, so node offsets and lines still apply
/// to the original source. The filler starts with `¡`, which is in range and,
/// like the characters it replaces, is neither a digit nor able to start a
/// variable name, so the source parses the same (except for rare heredoc
/// delimiters such as `{Ā`, which the scanner truncates to 8-bit characters).
pub(crate) fn mask_unsafe_chars(source: &str) -> Cow<'_, str> {
    let mut masked = String::new();
    let mut copied = 0;
    let mut state = State::Outside;
    for (at, c) in source.char_indices() {
        state = match (state, c) {
            (_, '{') => State::Start,
            (State::Start | State::End, '0'..='9') => state,
            (State::Start, '.') => State::Dot,
            (State::Dot, '.') => State::End,
            (State::Start | State::End, c) if c > '\u{ff}' => {
                masked.push_str(&source[copied..at]);
                masked.push_str(match c.len_utf8() {
                    2 => "¡",
                    3 => "¡_",
                    _ => "¡¡",
                });
                copied = at + c.len_utf8();
                State::Outside
            }
            _ => State::Outside,
        };
    }
    if copied == 0 {
        return Cow::Borrowed(source);
    }
    masked.push_str(&source[copied..]);
    Cow::Owned(masked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_only_what_reaches_isdigit() {
        for (source, expected) in [
            ("d{\u{1c78c}e 1 in1)", "d{¡¡e 1 in1)"),
            ("{Ā", "{¡"),
            ("{12あ", "{12¡_"),
            ("{1..あ}", "{1..¡_}"),
            ("{1..23あ}", "{1..23¡_}"),
            ("{{あい", "{{¡_い"),
        ] {
            let masked = mask_unsafe_chars(source);
            assert_eq!(masked, expected);
            assert_eq!(masked.len(), source.len());
        }
    }

    #[test]
    fn leaves_other_text_borrowed() {
        for source in [
            "echo あ {1..3}",
            "{ あ; }",
            "{a,あ}",
            "{1.あ",
            "{é",
            "{1..3}あ",
        ] {
            assert!(matches!(mask_unsafe_chars(source), Cow::Borrowed(s) if s == source));
        }
    }
}
