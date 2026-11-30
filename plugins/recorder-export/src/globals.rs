//! The flow's injected globals (RB-100-02): the module form destructures only those its body
//! uses, so a linter's unused-variable rule finds none. The body is generated code: strings in
//! quotes, regular expressions (`js::whole_text`) and `//` comments are skipped, a template
//! literal's text too but not its `${...}` substitutions; a name after a `.` is a property, not
//! the global.

/// The globals rBrowser's flow runner passes, in its order.
pub const GLOBALS: [&str; 5] = ["page", "view", "expect", "env", "step"];

/// The `names` used as free identifiers in `code`, in the order of `names`.
pub fn used(code: &str, names: &[&'static str]) -> Vec<&'static str> {
    let identifiers = identifiers(code);
    names
        .iter()
        .copied()
        .filter(|name| identifiers.iter().any(|found| found == name))
        .collect()
}

/// Every identifier of `code` outside strings, regular expressions and comments that does not
/// follow a `.`.
fn identifiers(code: &str) -> Vec<&str> {
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    // The last byte that is no white space: a `/` after an operand is a division.
    let mut previous: Option<u8> = None;
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let mut next = byte;
        match byte {
            b'\'' | b'"' => at = literal_end(bytes, at),
            b'`' => at = template_end(code, at, &mut found),
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                at = bytes[at..]
                    .iter()
                    .position(|b| *b == b'\n')
                    .map_or(bytes.len(), |end| at + end);
                continue;
            }
            b'/' if previous.is_none_or(|p| b"(,=:[!&|?{};".contains(&p)) => {
                at = literal_end(bytes, at);
            }
            b if is_start(b) => {
                let end = bytes[at..]
                    .iter()
                    .position(|b| !is_part(*b))
                    .map_or(bytes.len(), |end| at + end);
                if previous != Some(b'.') {
                    found.push(&code[at..end]);
                }
                next = b'a';
                at = end;
            }
            b if b.is_ascii_whitespace() => {
                at += 1;
                continue;
            }
            _ => at += 1,
        }
        previous = Some(next);
    }
    found
}

/// The index after the string or regular expression that opens at `start`; the text's end when
/// it does not close. A `/` in a regular expression's character class does not close it.
fn literal_end(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut class = false;
    let mut at = start + 1;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\\' => at += 2,
            b'[' if quote == b'/' => {
                class = true;
                at += 1;
            }
            b']' if quote == b'/' => {
                class = false;
                at += 1;
            }
            b if b == quote && !class => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

/// The index after the template literal that opens at `start`, its `${...}` substitutions read
/// as code into `found`; the text's end when it does not close.
fn template_end<'a>(code: &'a str, start: usize, found: &mut Vec<&'a str>) -> usize {
    let bytes = code.as_bytes();
    let mut at = start + 1;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\\' => at += 2,
            b'`' => return at + 1,
            b'$' if bytes.get(at + 1) == Some(&b'{') => {
                let open = at + 2;
                let close = substitution_end(code, open);
                found.extend(identifiers(&code[open..close]));
                at = close + 1;
            }
            _ => at += 1,
        }
    }
    bytes.len()
}

/// The index of the `}` that closes the substitution whose code starts at `open`, strings and
/// nested templates inside skipped; the text's end when it does not close.
fn substitution_end(code: &str, open: usize) -> usize {
    let bytes = code.as_bytes();
    let mut depth = 0_usize;
    let mut at = open;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\'' | b'"' => at = literal_end(bytes, at),
            b'`' => at = template_end(code, at, &mut Vec::new()),
            b'{' => {
                depth += 1;
                at += 1;
            }
            b'}' if depth == 0 => return at,
            b'}' => {
                depth -= 1;
                at += 1;
            }
            _ => at += 1,
        }
    }
    bytes.len()
}

fn is_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

fn is_part(byte: u8) -> bool {
    is_start(byte) || byte.is_ascii_digit()
}

#[cfg(test)]
#[path = "globals_tests.rs"]
mod tests;
