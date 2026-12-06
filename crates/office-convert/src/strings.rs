use crate::xml::{Event, Ns, Path};
use std::rc::Rc;

// Decode ST_Xstring once. In "_x005F_x000D_" the first escape quotes the
// underscore, so the result must be the literal seven characters "_x000D_".
pub(crate) fn unescape(s: &str) -> String {
    fn unit(s: &str) -> Option<u16> {
        let bytes = s.as_bytes().get(..7)?;
        (bytes.starts_with(b"_x")
            && bytes[6] == b'_'
            && bytes[2..6].iter().all(u8::is_ascii_hexdigit))
        .then(|| u16::from_str_radix(&s[2..6], 16).ok())
        .flatten()
    }
    let mut rest = s;
    let mut out = String::with_capacity(s.len());
    while let Some(i) = rest.find("_x") {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(high) = unit(rest) {
            rest = &rest[7..];
            let value = if (0xd800..=0xdbff).contains(&high) {
                if let Some(low) = unit(rest).filter(|u| (0xdc00..=0xdfff).contains(u)) {
                    rest = &rest[7..];
                    0x10000 + (u32::from(high - 0xd800) << 10) + u32::from(low - 0xdc00)
                } else {
                    u32::from(high)
                }
            } else {
                u32::from(high)
            };
            out.push(char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER));
        } else {
            out.push('_');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

pub(crate) fn inline_text(path: &Path) -> bool {
    path.is(
        Ns::Sheet,
        &["worksheet", "sheetData", "row", "c", "is", "t"],
    ) || path.is(
        Ns::Sheet,
        &["worksheet", "sheetData", "row", "c", "is", "r", "t"],
    )
}

pub(crate) fn shared(
    path: &Path,
    event: Event,
    text: &mut String,
    strings: &mut Vec<Rc<str>>,
) -> crate::Result<()> {
    path.root(Ns::Sheet, "sst")?;
    match event {
        Event::Text(s)
            if path.is(Ns::Sheet, &["sst", "si", "t"])
                || path.is(Ns::Sheet, &["sst", "si", "r", "t"]) =>
        {
            text.push_str(&s)
        }
        Event::End if path.is(Ns::Sheet, &["sst", "si"]) => {
            strings.push(unescape(text).into());
            text.clear();
        }
        _ => (),
    }
    Ok(())
}
