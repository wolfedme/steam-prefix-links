//! Parsers for Valve's KeyValues formats: text (.acf/.vdf) and binary (shortcuts.vdf).
//! Both are forgiving: malformed input yields what parsed so far, never a panic.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Int(i32),
    Map(Map),
}

/// Ordered map with case-insensitive lookup (Valve isn't consistent about key case).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Map(pub Vec<(String, Value)>);

impl Map {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }
    pub fn map(&self, key: &str) -> Option<&Map> {
        match self.get(key) {
            Some(Value::Map(m)) => Some(m),
            _ => None,
        }
    }
    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Value::Str(s)) => Some(s),
            _ => None,
        }
    }
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.0.iter().map(|(_, v)| v)
    }
}

enum Tok {
    Str(String),
    Open,
    Close,
}

fn tokenize(text: &str) -> Vec<Tok> {
    let mut toks = Vec::new();
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' => toks.push(Tok::Open),
            '}' => toks.push(Tok::Close),
            '"' => {
                let mut s = String::new();
                while let Some(c) = it.next() {
                    match c {
                        '"' => break,
                        '\\' => match it.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some(o) => s.push(o),
                            None => break,
                        },
                        o => s.push(o),
                    }
                }
                toks.push(Tok::Str(s));
            }
            '/' if it.peek() == Some(&'/') => {
                for c in it.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => {}
            c => {
                let mut s = String::from(c);
                while let Some(&n) = it.peek() {
                    if n.is_whitespace() || n == '{' || n == '}' || n == '"' {
                        break;
                    }
                    s.push(n);
                    it.next();
                }
                toks.push(Tok::Str(s));
            }
        }
    }
    toks
}

pub fn parse_text(text: &str) -> Map {
    let mut stack: Vec<(Option<String>, Map)> = vec![(None, Map::default())];
    let mut key: Option<String> = None;
    for tok in tokenize(text) {
        match tok {
            Tok::Open => stack.push((key.take(), Map::default())),
            Tok::Close => {
                if stack.len() > 1 {
                    let (k, m) = stack.pop().unwrap();
                    if let Some(k) = k {
                        stack.last_mut().unwrap().1 .0.push((k, Value::Map(m)));
                    }
                }
                key = None;
            }
            Tok::Str(s) => match key.take() {
                None => key = Some(s),
                Some(k) => stack.last_mut().unwrap().1 .0.push((k, Value::Str(s))),
            },
        }
    }
    // Close anything left open by truncated input.
    while stack.len() > 1 {
        let (k, m) = stack.pop().unwrap();
        if let Some(k) = k {
            stack.last_mut().unwrap().1 .0.push((k, Value::Map(m)));
        }
    }
    stack.pop().unwrap().1
}

struct Bin<'a> {
    d: &'a [u8],
    p: usize,
}

impl Bin<'_> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.d.get(self.p)?;
        self.p += 1;
        Some(b)
    }
    fn cstr(&mut self) -> Option<String> {
        let rest = self.d.get(self.p..)?;
        let end = rest.iter().position(|&b| b == 0)?;
        let s = String::from_utf8_lossy(&rest[..end]).into_owned();
        self.p += end + 1;
        Some(s)
    }
    fn skip(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.d.get(self.p..self.p + n)?;
        self.p += n;
        Some(s)
    }
    fn map(&mut self, depth: u8) -> Option<Map> {
        if depth > 32 {
            return None;
        }
        let mut m = Map::default();
        loop {
            let t = self.byte()?;
            if t == 0x08 {
                return Some(m);
            }
            let k = self.cstr()?;
            let v = match t {
                0x00 => Value::Map(self.map(depth + 1)?),
                0x01 => Value::Str(self.cstr()?),
                0x02 => Value::Int(i32::from_le_bytes(self.skip(4)?.try_into().ok()?)),
                0x07 => {
                    self.skip(8)?;
                    continue;
                }
                _ => return None,
            };
            m.0.push((k, v));
        }
    }
}

/// Binary shortcuts.vdf → { unsigned appid as string: AppName }.
pub fn parse_shortcuts(data: &[u8]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(top) = (Bin { d: data, p: 0 }).map(0) else {
        return out;
    };
    let Some(shortcuts) = top.map("shortcuts") else {
        return out;
    };
    for entry in shortcuts.values() {
        let Value::Map(e) = entry else { continue };
        let (Some(Value::Int(id)), Some(name)) = (e.get("appid"), e.str("appname")) else {
            continue;
        };
        if !name.trim().is_empty() {
            out.insert((*id as u32).to_string(), name.to_string());
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Build a shortcuts.vdf the way Steam writes it.
    pub fn binary_shortcuts(entries: &[(i32, &str)]) -> Vec<u8> {
        let s = |k: &str, v: &str| [&[1u8][..], k.as_bytes(), &[0], v.as_bytes(), &[0]].concat();
        let mut out = b"\x00shortcuts\x00".to_vec();
        for (i, (id, name)) in entries.iter().enumerate() {
            out.extend([&[0u8][..], i.to_string().as_bytes(), &[0]].concat());
            out.extend([&[2u8][..], b"appid\0", &id.to_le_bytes()].concat());
            out.extend(s("AppName", name));
            out.extend(s("Exe", "\"/usr/bin/x\""));
            out.extend(b"\x00tags\x00");
            out.extend(s("0", "fav"));
            out.extend(b"\x08\x08");
        }
        out.extend(b"\x08\x08");
        out
    }

    #[test]
    fn text_nested_escapes_comments() {
        let m = parse_text(
            "// c\n\"AppState\"\n{\n \"appid\" \"1245620\"\n \"Name\" \"ELDEN RING \\\"Deluxe\\\"\"\n \"UserConfig\" { \"language\" \"german\" }\n}\n",
        );
        let a = m.map("appstate").unwrap();
        assert_eq!(a.str("appid"), Some("1245620"));
        assert_eq!(a.str("name"), Some("ELDEN RING \"Deluxe\""));
        assert_eq!(a.map("userconfig").unwrap().str("language"), Some("german"));
    }

    #[test]
    fn text_truncated_does_not_panic() {
        let m = parse_text("\"a\" { \"b\" \"c\" \"d");
        assert_eq!(m.map("a").unwrap().str("b"), Some("c"));
    }

    #[test]
    fn shortcuts_signed_appid_becomes_unsigned() {
        let got = parse_shortcuts(&binary_shortcuts(&[
            (-1234567890, "Heroic"),
            (42, "RetroArch"),
        ]));
        assert_eq!(
            got.get(&((-1234567890i32) as u32).to_string())
                .map(String::as_str),
            Some("Heroic")
        );
        assert_eq!(got.get("42").map(String::as_str), Some("RetroArch"));
    }

    #[test]
    fn shortcuts_truncated_or_empty() {
        let d = binary_shortcuts(&[(7, "Game")]);
        for n in 0..d.len() {
            let _ = parse_shortcuts(&d[..n]); // must never panic
        }
        assert!(parse_shortcuts(b"").is_empty());
    }
}
