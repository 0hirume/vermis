use std::fmt::Write;

pub(super) fn number(value: f64) -> String {
    if value.is_infinite() {
        "1e999".to_owned()
    } else if value != 0.0 && !(1e-5..1e17).contains(&value) {
        format!("{value:e}")
    } else {
        value.to_string()
    }
}

pub(super) fn string(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() + 2);
    text.push('"');

    for chunk in bytes.utf8_chunks() {
        for character in chunk.valid().chars() {
            match character {
                '"' => text.push_str("\\\""),
                '\\' => text.push_str("\\\\"),
                '\n' => text.push_str("\\n"),
                '\r' => text.push_str("\\r"),
                '\t' => text.push_str("\\t"),
                '\0'..='\x1f' | '\x7f' => escape(&mut text, character as u8),
                _ => text.push(character),
            }
        }

        for byte in chunk.invalid() {
            escape(&mut text, *byte);
        }
    }

    text.push('"');

    text
}

fn escape(text: &mut String, byte: u8) {
    write!(text, "\\x{byte:02x}").expect("writing to a string succeeds");
}
