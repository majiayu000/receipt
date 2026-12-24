//! Lexical boundaries for the transcript command-evidence heuristic.

/// Split on `&&`, `||`, `;`, `|` and newlines outside quotes and escapes
/// (`rg 'a|b'` and a multi-line `git commit -m "…"` each stay one segment).
/// A shell comment starts with an unquoted, unescaped '#' at a word boundary.
pub(super) fn segments(command: &str) -> Vec<&str> {
    let mut out = vec![];
    let (mut start, mut quote) = (0, None::<char>);
    let mut word_start = true;
    let mut chars = command.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match (quote, c) {
            (Some('"'), '\\')
                if matches!(chars.peek(), Some((_, '$' | '`' | '"' | '\\' | '\n'))) =>
            {
                chars.next();
            }
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\\') => {
                // A backslash protects the next character, including delimiters
                // and whitespace. A backslash-newline is a continuation, not
                // the beginning of another command or word.
                if chars.next().is_some_and(|(_, next)| next != '\n') {
                    word_start = false;
                }
            }
            (None, '#') if word_start => {
                if !command[start..i].trim().is_empty() {
                    out.push(&command[start..i]);
                }
                while chars.peek().is_some_and(|(_, n)| *n != '\n') {
                    chars.next();
                }
                start = chars.peek().map_or(command.len(), |(j, _)| *j);
            }
            (None, '\'' | '"') => {
                quote = Some(c);
                word_start = false;
            }
            (None, '\n') => {
                out.push(&command[start..i]);
                start = i + 1;
                word_start = true;
            }
            (None, ';' | '|' | '&') => {
                if c == '&' && chars.peek().map(|(_, n)| *n) != Some('&') {
                    // '&' also starts a word boundary for an adjacent comment.
                    // Do not split on it; descriptor redirections use it too.
                    word_start = true;
                    continue;
                }
                out.push(&command[start..i]);
                if matches!(chars.peek(), Some((_, '|' | '&'))) {
                    chars.next();
                }
                start = chars.peek().map_or(command.len(), |(j, _)| *j);
                word_start = true;
            }
            (None, ' ' | '\t') => word_start = true,
            (None, _) => word_start = false,
        }
    }
    out.push(&command[start..]);
    out
}
