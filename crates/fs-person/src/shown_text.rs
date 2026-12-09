//! Whether a text that comes back from an input is the text it was filled with (the name, the address).
//!
//! Pattern: Value Object ([`ShownText`]: the text a form shows for a structured value, which says itself whether a sent text is
//! it; sent back, it must not replace the text or cost the parts behind it). The
//! commands format has no multi-line input, so a one-line input may hand a multi-line address back with its line breaks
//! dropped or turned into blanks; that is no change. Deviation: none.

/// The lines of a text, each with its blanks evened out; empty lines are no lines.
fn lines(text: &str) -> Vec<String> {
    text.split([
        '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
    ])
    .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
    .filter(|line| !line.is_empty())
    .collect()
}

/// The text a name or an address is shown with (`full`, or its parts joined).
pub(crate) struct ShownText(Vec<String>);

impl ShownText {
    pub(crate) fn new(text: &str) -> Self {
        Self(lines(text))
    }

    /// Whether `sent` is this text: line by line, or, if it came back as one line, with every line break dropped or turned
    /// into a blank. Blanks inside a line count (`1 2` is not `12`).
    pub(crate) fn is_sent_back(&self, sent: &str) -> bool {
        let sent = lines(sent);
        let [one] = sent.as_slice() else {
            return sent == self.0;
        };
        let mut rest = one.as_str();
        for (i, line) in self.0.iter().enumerate() {
            if i > 0 {
                rest = rest.strip_prefix(' ').unwrap_or(rest);
            }
            let Some(after) = rest.strip_prefix(line.as_str()) else {
                return false;
            };
            rest = after;
        }
        rest.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::ShownText;

    #[test]
    fn dropped_or_blanked_line_breaks_are_the_same_text() {
        let shown = ShownText::new("Road 1 \r\n12345  Town\n\nLand");
        for sent in [
            "Road 1 12345 Town Land",
            "Road 112345  TownLand",
            "Road 1  12345 Town Land",
            "Road 1\n12345 Town\nLand",
        ] {
            assert!(shown.is_sent_back(sent), "{sent:?}");
        }
    }

    #[test]
    fn any_other_text_is_a_change() {
        let shown = ShownText::new("Road 1 2\nTown");
        for sent in [
            "Road 12 Town",
            "Road1 2 Town",
            "Road 1 2 To wn",
            "Road 1 2",
            "Road 1 2 Town 3",
            "Road 1\n2 Town",
            "Town Road 1 2",
        ] {
            assert!(!shown.is_sent_back(sent), "{sent:?}");
        }
    }
}
