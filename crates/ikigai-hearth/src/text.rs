//! Text from a file or a peer, made safe to print in a terminal.

use std::borrow::Cow;

/// `text` with every control character and every direction-changing character spelled out, so
/// that a file name or a value cannot move the cursor, hide a line or reorder one.
pub(crate) fn plain(text: &str) -> Cow<'_, str> {
    if !text.chars().any(unprintable) {
        return Cow::Borrowed(text);
    }
    let spelled = |c: char| match unprintable(c) {
        true => c.escape_unicode().to_string(),
        false => c.to_string(),
    };
    Cow::Owned(text.chars().map(spelled).collect())
}

fn unprintable(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `items` as a person lists them: `a`, `a or b`, `a, b or c`.
pub(crate) fn either(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_string(),
        [most @ .., last] => format!("{} or {last}", most.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_character_is_spelled_out() {
        assert_eq!(plain("notes"), "notes");
        assert_eq!(plain("a\u{1b}[2Jb"), "a\\u{1b}[2Jb");
        assert_eq!(plain("a\u{202e}b\n"), "a\\u{202e}b\\u{a}");
    }

    #[test]
    fn a_list_reads_as_words() {
        assert_eq!(either(&["a"]), "a");
        assert_eq!(either(&["a", "b", "c"]), "a, b or c");
    }
}
