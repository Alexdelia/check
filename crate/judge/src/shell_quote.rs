use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

const PLAIN_SIGN_LIST: &str = "%+,-./:=@_";

pub(crate) fn shell_quoted(word: &OsStr) -> String {
	match word.to_str() {
		Some(text) if !text.is_empty() && text.chars().all(is_plain) => text.to_owned(),
		Some(text) if !text.chars().any(char::is_control) => {
			format!("'{quoted}'", quoted = text.replace('\'', r"'\''"))
		}
		_ => format!(
			"$'{escaped}'",
			escaped = word
				.as_bytes()
				.iter()
				.copied()
				.map(escaped_byte)
				.collect::<String>()
		),
	}
}

fn escaped_byte(byte: u8) -> String {
	match byte {
		b'\\' | b'\'' => format!("\\{character}", character = char::from(byte)),
		b' '..=b'~' => char::from(byte).to_string(),
		_ => format!("\\x{byte:02x}"),
	}
}

fn is_plain(character: char) -> bool {
	character.is_ascii_alphanumeric() || PLAIN_SIGN_LIST.contains(character)
}
