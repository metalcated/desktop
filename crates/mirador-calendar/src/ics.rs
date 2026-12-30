//! iCalendar text (RFC 5545) as a tree of components and properties, and back.
//!
//! Everything in a file is kept, known or not: a calendar app that wrote a property Mirador
//! has no use for finds it there again after an event was changed here. Parameters are kept
//! as they were written, quotes and all.

use std::fmt::Write as _;

use anyhow::{Result, bail};

/// The largest file read. Calendars by link are whole calendars: a busy one is a few MB.
pub const MOST_BYTES: usize = 32 * 1024 * 1024;
/// How deep components nest at most: a VALARM in a VEVENT in a VCALENDAR is three.
const MOST_DEPTH: usize = 8;

/// `BEGIN:NAME` to `END:NAME`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Component {
    pub name: String,
    pub props: Vec<Prop>,
    pub children: Vec<Component>,
}

/// A content line: `NAME;PARAM=value:VALUE`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prop {
    /// In capitals.
    pub name: String,
    /// The names in capitals, the values as written (quoted or not).
    params: Vec<(String, String)>,
    /// As written: a text's escapes are undone by `text`.
    pub value: String,
}

impl Prop {
    pub fn new(name: &str, value: impl Into<String>) -> Self {
        Prop {
            name: name.to_string(),
            params: Vec::new(),
            value: value.into(),
        }
    }

    /// A TEXT property, its value escaped.
    pub fn of_text(name: &str, text: &str) -> Self {
        Prop::new(name, escape(text))
    }

    pub fn with(mut self, param: &str, value: &str) -> Self {
        self.set_param(param, value);
        self
    }

    /// A parameter's value, without its quotes.
    pub fn param(&self, name: &str) -> Option<String> {
        self.params
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| uncaret(v.trim().trim_matches('"')))
    }

    pub fn is_param(&self, name: &str, value: &str) -> bool {
        self.param(name)
            .is_some_and(|v| v.eq_ignore_ascii_case(value))
    }

    pub fn set_param(&mut self, name: &str, value: &str) {
        let value = caret(value);
        let value = if value.contains([':', ';', ',']) {
            format!("\"{value}\"")
        } else {
            value
        };
        match self.params.iter_mut().find(|(k, _)| k == name) {
            Some((_, v)) => *v = value,
            None => self.params.push((name.to_string(), value)),
        }
    }

    pub fn drop_param(&mut self, name: &str) {
        self.params.retain(|(k, _)| k != name);
    }

    /// The value as text, its escapes undone.
    pub fn text(&self) -> String {
        unescape(&self.value)
    }
}

impl Component {
    pub fn new(name: &str) -> Self {
        Component {
            name: name.to_string(),
            ..Component::default()
        }
    }

    pub fn prop(&self, name: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.name == name)
    }

    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Prop> {
        self.props.iter().filter(move |p| p.name == name)
    }

    /// A text property's words, if it has any.
    pub fn text(&self, name: &str) -> Option<String> {
        self.prop(name)
            .map(|p| p.text().trim().to_string())
            .filter(|t| !t.is_empty())
    }

    /// Puts `prop` where the first of its name was, or last; any others of that name go.
    pub fn set(&mut self, prop: Prop) {
        match self.props.iter().position(|p| p.name == prop.name) {
            Some(at) => {
                let name = prop.name.clone();
                self.props[at] = prop;
                let mut i = 0;
                self.props.retain(|p| {
                    i += 1;
                    p.name != name || i - 1 == at
                });
            }
            None => self.props.push(prop),
        }
    }

    /// Sets a text property, or takes it out when `text` is blank.
    pub fn set_text(&mut self, name: &str, text: &str) {
        if text.trim().is_empty() {
            self.drop(name);
        } else if self.prop(name).is_none_or(|p| p.text() != text) {
            // Its parameters (a language, an HTML twin) spoke of the old words.
            self.set(Prop::of_text(name, text));
        }
    }

    pub fn drop(&mut self, name: &str) {
        self.props.retain(|p| p.name != name);
    }

    pub fn kids<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Component> {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// The component as iCalendar writes it: CRLF after every line, none longer than 75
    /// bytes.
    pub fn write(&self) -> String {
        let mut out = String::new();
        self.write_to(&mut out);
        out
    }

    fn write_to(&self, out: &mut String) {
        fold(&format!("BEGIN:{}", self.name), out);
        for prop in &self.props {
            let mut line = prop.name.clone();
            for (name, value) in &prop.params {
                let _ = write!(line, ";{name}={value}");
            }
            line.push(':');
            line.push_str(&prop.value);
            fold(&line, out);
        }
        for child in &self.children {
            child.write_to(out);
        }
        fold(&format!("END:{}", self.name), out);
    }
}

/// Reads a file: its VCALENDAR. Several in one file (some exports) are read as one.
pub fn parse(bytes: &[u8]) -> Result<Component> {
    if bytes.len() > MOST_BYTES {
        bail!("the calendar file is too large");
    }
    let mut open: Vec<Component> = Vec::new();
    let mut root: Option<Component> = None;
    for line in unfold(bytes) {
        let Some(prop) = line_of(&line) else {
            continue;
        };
        match prop.name.as_str() {
            "BEGIN" => {
                if open.len() >= MOST_DEPTH {
                    bail!("the calendar file nests too deep");
                }
                open.push(Component::new(&prop.value.trim().to_ascii_uppercase()));
            }
            "END" => {
                let name = prop.value.trim().to_ascii_uppercase();
                // An END that closes nothing open is left out; one that closes something
                // further out closes what is inside it too.
                let Some(at) = open.iter().rposition(|c| c.name == name) else {
                    continue;
                };
                while open.len() > at {
                    close(&mut open, &mut root);
                }
            }
            _ => {
                if let Some(inside) = open.last_mut() {
                    inside.props.push(prop);
                }
            }
        }
    }
    // Cut short: what was read of it stands.
    while !open.is_empty() {
        close(&mut open, &mut root);
    }
    match root {
        Some(root) => Ok(root),
        None => bail!("this is not a calendar file"),
    }
}

fn close(open: &mut Vec<Component>, root: &mut Option<Component>) {
    let Some(done) = open.pop() else {
        return;
    };
    if let Some(parent) = open.last_mut() {
        parent.children.push(done);
        return;
    }
    let into = root.get_or_insert_with(|| Component::new("VCALENDAR"));
    if done.name == "VCALENDAR" {
        if into.props.is_empty() {
            into.props = done.props;
        }
        into.children.extend(done.children);
    } else {
        // An event with no calendar around it (some servers' errors, some invitations).
        into.children.push(done);
    }
}

/// The file's lines, folded ones joined. Joined as bytes: some apps fold in the middle of a
/// character.
fn unfold(bytes: &[u8]) -> Vec<String> {
    let mut lines: Vec<Vec<u8>> = Vec::new();
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    for line in bytes.split(|b| *b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        match (line.first(), lines.last_mut()) {
            (Some(b' ' | b'\t'), Some(last)) => last.extend_from_slice(&line[1..]),
            (None, _) => {}
            _ => lines.push(line.to_vec()),
        }
    }
    lines
        .into_iter()
        .map(|l| match String::from_utf8(l) {
            Ok(line) => line,
            Err(bad) => String::from_utf8_lossy(bad.as_bytes()).into_owned(),
        })
        .collect()
}

fn line_of(line: &str) -> Option<Prop> {
    // The colon and the semicolons outside quotes part the name, the parameters and the value.
    let mut quoted = false;
    let mut cuts = Vec::new();
    let mut colon = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => cuts.push(i),
            ':' if !quoted => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let colon = colon.or_else(|| {
        // A quote never closed: the first colon, then.
        cuts.clear();
        line.find(':')
    })?;
    cuts.push(colon);
    let name = line[..cuts[0]].trim().to_ascii_uppercase();
    if name.is_empty() {
        return None;
    }
    let params = cuts
        .windows(2)
        .filter_map(|w| line[w[0] + 1..w[1]].split_once('='))
        .map(|(k, v)| (k.trim().to_ascii_uppercase(), v.to_string()))
        .collect();
    Some(Prop {
        name,
        params,
        value: line[colon + 1..].to_string(),
    })
}

/// Writes a line, folded so that none is longer than 75 bytes, never inside a character.
fn fold(line: &str, out: &mut String) {
    // A line break in a value would start a line of its own.
    let line = line.replace(['\r', '\n'], " ");
    let mut room = 75;
    let mut used = 0;
    for c in line.chars() {
        if used + c.len_utf8() > room {
            out.push_str("\r\n ");
            used = 0;
            // The space that marks the fold counts.
            room = 74;
        }
        out.push(c);
        used += c.len_utf8();
    }
    out.push_str("\r\n");
}

/// Text as a TEXT value.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.replace("\r\n", "\n").chars() {
        match c {
            '\\' | ';' | ',' => {
                out.push('\\');
                out.push(c);
            }
            '\n' | '\r' => out.push_str("\\n"),
            c if c.is_control() && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// A TEXT value with its escapes undone.
pub fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// A parameter's value may hold no quote or line break: RFC 6868 writes them with a caret.
fn caret(value: &str) -> String {
    value
        .replace('^', "^^")
        .replace('"', "^'")
        .replace("\r\n", "^n")
        .replace(['\n', '\r'], "^n")
}

fn uncaret(value: &str) -> String {
    if !value.contains('^') {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        let next = (c == '^').then(|| chars.peek().copied()).flatten();
        match next {
            Some('^') => out.push('^'),
            Some('\'') => out.push('"'),
            Some('n') => out.push('\n'),
            _ => {
                out.push(c);
                continue;
            }
        }
        chars.next();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_read_is_written_again() {
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:1\r\n\
ATTENDEE;CN=\"Doe, Jane\";PARTSTAT=ACCEPTED;X-ODD=1:mailto:jane@example.com\r\n\
X-UNKNOWN;A=\"b:c\":kept as it is\\, really\r\nBEGIN:VALARM\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\n\
END:VEVENT\r\nEND:VCALENDAR\r\n";
        let root = parse(ics.as_bytes()).unwrap();
        assert_eq!(root.write(), ics);
        let who = root.children[0].prop("ATTENDEE").unwrap();
        assert_eq!(who.param("CN").as_deref(), Some("Doe, Jane"));
        assert_eq!(who.value, "mailto:jane@example.com");
    }

    #[test]
    fn long_lines_fold_between_characters_and_come_back() {
        let title = "Überraschungsfrühstück mit der ganzen Familie 🎉 ".repeat(6);
        let mut event = Component::new("VEVENT");
        event.set_text("SUMMARY", &title);
        let text = event.write();
        assert!(text.split("\r\n").all(|l| l.len() <= 75), "{text}");
        let back = parse(text.as_bytes()).unwrap();
        assert_eq!(back.children[0].prop("SUMMARY").unwrap().text(), title);
    }

    #[test]
    fn a_character_folded_in_two_is_joined() {
        // "é" is c3 a9: some apps count bytes and fold between the two.
        let ics = b"BEGIN:VEVENT\r\nSUMMARY:Caf\xc3\r\n \xa9\r\nEND:VEVENT\r\n";
        let root = parse(ics).unwrap();
        assert_eq!(root.children[0].text("SUMMARY").as_deref(), Some("Café"));
    }

    #[test]
    fn text_is_escaped_and_back() {
        let said = "a, b; c\\d\nnext line";
        assert_eq!(escape(said), "a\\, b\\; c\\\\d\\nnext line");
        assert_eq!(unescape(&escape(said)), said);
    }

    #[test]
    fn a_parameter_can_hold_quotes_and_commas() {
        let prop = Prop::new("ATTENDEE", "mailto:a@example.com").with("CN", "Al \"Ace\" B, Jr");
        let mut event = Component::new("VEVENT");
        event.props.push(prop);
        let back = parse(event.write().as_bytes()).unwrap();
        assert_eq!(
            back.children[0].props[0].param("CN").as_deref(),
            Some("Al \"Ace\" B, Jr")
        );
    }

    #[test]
    fn a_broken_file_is_read_as_far_as_it_goes() {
        let cut = b"BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:1\nSUMMARY:Cut";
        let root = parse(cut).unwrap();
        assert_eq!(root.children[0].text("SUMMARY").as_deref(), Some("Cut"));
        assert!(parse(b"").is_err());
        assert!(parse(b"<html>nope</html>").is_err());
        let deep = "BEGIN:A\n".repeat(100);
        assert!(parse(deep.as_bytes()).is_err());
    }

    #[test]
    fn setting_a_property_leaves_one_of_it() {
        let mut event = Component::new("VEVENT");
        event.props.push(Prop::new("A", "1"));
        event.props.push(Prop::new("B", "2"));
        event.props.push(Prop::new("A", "3"));
        event.set(Prop::new("A", "4"));
        let left: Vec<_> = event.props.iter().map(|p| p.value.as_str()).collect();
        assert_eq!(left, ["4", "2"]);
    }
}
