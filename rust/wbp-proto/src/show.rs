//! Every field of a packet as text, the way `parity/Parity.java` prints the Java's: so the two parsers can be
//! compared field by field. Numbers in decimal, floats as their raw bits, strings as `s` + UTF-8 hex (`-` for none),
//! lists as `[a b]`, records as `{name=value ...}` with fields in name order, by their Java names.

pub trait Show {
    fn show(&self) -> String;
}

macro_rules! show_plain {
    ($($t:ty),*) => {$(
        impl Show for $t {
            fn show(&self) -> String {
                self.to_string()
            }
        }
    )*};
}

show_plain!(i8, i16, i32, i64, u8, u16, u32, bool);

impl Show for f32 {
    fn show(&self) -> String {
        (self.to_bits() as i32).to_string()
    }
}

impl Show for String {
    fn show(&self) -> String {
        let mut s = String::with_capacity(1 + 2 * self.len());
        s.push('s');
        for b in self.bytes() {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }
}

impl<T: Show> Show for Option<T> {
    fn show(&self) -> String {
        match self {
            Some(v) => v.show(),
            None => "-".into(),
        }
    }
}

impl<T: Show> Show for Vec<T> {
    fn show(&self) -> String {
        let items: Vec<String> = self.iter().map(Show::show).collect();
        format!("[{}]", items.join(" "))
    }
}

/// A record's fields: `{name=value ...}`, sorted by name.
pub fn record(mut fields: Vec<(&'static str, String)>) -> String {
    fields.sort_by(|a, b| a.0.cmp(b.0));
    let parts: Vec<String> = fields
        .into_iter()
        .map(|(n, v)| format!("{n}={v}"))
        .collect();
    format!("{{{}}}", parts.join(" "))
}
