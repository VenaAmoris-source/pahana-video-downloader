use super::{Error, Result};
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(BTreeMap<String, J>),
}
impl J {
    pub fn get(&self, k: &str) -> &J {
        if let J::Obj(m) = self {
            m.get(k).unwrap_or(&J::Null)
        } else {
            &J::Null
        }
    }
    pub fn text(&self) -> &str {
        if let J::Str(s) = self {
            s
        } else {
            ""
        }
    }
    pub fn arr(&self) -> &[J] {
        if let J::Arr(a) = self {
            a
        } else {
            &[]
        }
    }
    pub fn num(&self) -> f64 {
        match self {
            J::Num(n) => *n,
            J::Str(s) => s.parse().unwrap_or(0.),
            _ => 0.,
        }
    }
    pub fn first(&self, keys: &[&str]) -> &J {
        keys.iter()
            .map(|k| self.get(k))
            .find(|v| !matches!(v, J::Null))
            .unwrap_or(&J::Null)
    }
    pub fn stringify(&self) -> String {
        let mut s = String::new();
        self.write(&mut s);
        s
    }
    fn write(&self, s: &mut String) {
        match self {
            J::Null => s.push_str("null"),
            J::Bool(v) => s.push_str(if *v { "true" } else { "false" }),
            J::Num(n) => {
                if n.is_finite() {
                    let _ = write!(s, "{n}");
                } else {
                    s.push_str("null")
                }
            }
            J::Str(v) => quote(s, v),
            J::Arr(a) => {
                s.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        s.push(',')
                    }
                    v.write(s)
                }
                s.push(']')
            }
            J::Obj(o) => {
                s.push('{');
                for (i, (k, v)) in o.iter().enumerate() {
                    if i > 0 {
                        s.push(',')
                    }
                    quote(s, k);
                    s.push(':');
                    v.write(s)
                }
                s.push('}')
            }
        }
    }
}
impl From<&str> for J {
    fn from(s: &str) -> Self {
        J::Str(s.into())
    }
}
impl From<String> for J {
    fn from(s: String) -> Self {
        J::Str(s)
    }
}
impl From<bool> for J {
    fn from(b: bool) -> Self {
        J::Bool(b)
    }
}
impl From<u64> for J {
    fn from(n: u64) -> Self {
        J::Num(n as f64)
    }
}
impl From<f64> for J {
    fn from(n: f64) -> Self {
        J::Num(n)
    }
}
pub fn obj<const N: usize>(items: [(&str, J); N]) -> J {
    J::Obj(items.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            _ => out.push(c),
        }
    }
    out.push('"')
}
fn bad() -> Error {
    Error::new(422, "Dữ liệu JSON không hợp lệ.")
}
struct Parser<'a> {
    s: &'a [u8],
    pos: usize,
    nodes: usize,
}
impl Parser<'_> {
    fn peek(&self) -> u8 {
        *self.s.get(self.pos).unwrap_or(&0)
    }
    fn ws(&mut self) {
        while matches!(self.peek(), b' ' | b'\t' | b'\r' | b'\n') {
            self.pos += 1
        }
    }
    fn take(&mut self, b: u8) -> Result<()> {
        if self.s.get(self.pos) == Some(&b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(bad())
        }
    }
    fn word(&mut self, w: &[u8]) -> Result<()> {
        if self.s[self.pos..].starts_with(w) {
            self.pos += w.len();
            Ok(())
        } else {
            Err(bad())
        }
    }
    fn digits(&mut self) -> Result<()> {
        let start = self.pos;
        while self.peek().is_ascii_digit() {
            self.pos += 1
        }
        if self.pos == start {
            Err(bad())
        } else {
            Ok(())
        }
    }
    fn hex(&mut self) -> Result<u32> {
        let s = self.s.get(self.pos..self.pos + 4).ok_or_else(bad)?;
        self.pos += 4;
        u32::from_str_radix(std::str::from_utf8(s).map_err(|_| bad())?, 16).map_err(|_| bad())
    }
    fn string(&mut self) -> Result<String> {
        self.take(b'"')?;
        let mut out = Vec::new();
        loop {
            let c = self.peek();
            self.pos += 1;
            match c {
                0..=31 => return Err(bad()),
                b'"' => break,
                b'\\' => {
                    let c = self.peek();
                    self.pos += 1;
                    match c {
                        b'"' | b'/' | b'\\' => out.push(c),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(10),
                        b'r' => out.push(13),
                        b't' => out.push(9),
                        b'u' => {
                            let mut n = self.hex()?;
                            if (0xd800..0xdc00).contains(&n) {
                                self.word(b"\\u")?;
                                let l = self.hex()?;
                                if !(0xdc00..0xe000).contains(&l) {
                                    return Err(bad());
                                }
                                n = 0x10000 + ((n - 0xd800) << 10) + (l - 0xdc00)
                            }
                            let ch = char::from_u32(n).ok_or_else(bad)?;
                            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes())
                        }
                        _ => return Err(bad()),
                    }
                }
                _ => out.push(c),
            }
        }
        String::from_utf8(out).map_err(|_| bad())
    }
    fn value(&mut self, d: u8) -> Result<J> {
        self.ws();
        self.nodes += 1;
        if d > 80 || self.nodes > 400000 {
            return Err(bad());
        }
        match self.peek() {
            b'"' => Ok(self.string()?.into()),
            b'n' => {
                self.word(b"null")?;
                Ok(J::Null)
            }
            b't' => {
                self.word(b"true")?;
                Ok(true.into())
            }
            b'f' => {
                self.word(b"false")?;
                Ok(false.into())
            }
            b'{' => {
                self.pos += 1;
                let mut o = BTreeMap::new();
                self.ws();
                if self.peek() != b'}' {
                    loop {
                        self.ws();
                        let k = self.string()?;
                        self.ws();
                        self.take(b':')?;
                        o.insert(k, self.value(d + 1)?);
                        self.ws();
                        if self.peek() != b',' {
                            break;
                        }
                        self.pos += 1
                    }
                }
                self.take(b'}')?;
                Ok(J::Obj(o))
            }
            b'[' => {
                self.pos += 1;
                let mut a = Vec::new();
                self.ws();
                if self.peek() != b']' {
                    loop {
                        a.push(self.value(d + 1)?);
                        self.ws();
                        if self.peek() != b',' {
                            break;
                        }
                        self.pos += 1
                    }
                }
                self.take(b']')?;
                Ok(J::Arr(a))
            }
            b'0'..=b'9' | b'-' => {
                let start = self.pos;
                if self.peek() == b'-' {
                    self.pos += 1
                }
                if self.peek() == b'0' {
                    self.pos += 1
                } else {
                    self.digits()?
                }
                if self.peek() == b'.' {
                    self.pos += 1;
                    self.digits()?
                }
                if matches!(self.peek(), b'e' | b'E') {
                    self.pos += 1;
                    if matches!(self.peek(), b'-' | b'+') {
                        self.pos += 1
                    }
                    self.digits()?
                }
                let n = std::str::from_utf8(&self.s[start..self.pos])
                    .map_err(|_| bad())?
                    .parse::<f64>()
                    .map_err(|_| bad())?;
                if !n.is_finite() {
                    return Err(bad());
                }
                Ok(n.into())
            }
            _ => Err(bad()),
        }
    }
}
pub fn prefix(s: &str) -> Result<(J, usize)> {
    let mut p = Parser {
        s: s.as_bytes(),
        pos: 0,
        nodes: 0,
    };
    let v = p.value(0)?;
    p.ws();
    Ok((v, p.pos))
}
pub fn parse(s: &str) -> Result<J> {
    let (v, n) = prefix(s)?;
    if n == s.len() {
        Ok(v)
    } else {
        Err(bad())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_and_bounds() {
        assert_eq!(
            parse(r#"{"x":"\ud83d\udcfa"}"#).unwrap().get("x").text(),
            "📺"
        );
        for s in ["[1,]", "01", "\"\\ud800\"", "1e", "1e999", "null x"] {
            assert!(parse(s).is_err())
        }
    }
}
