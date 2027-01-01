use crate::regex_reader::RegexReader;

const BYTE_LIMIT: u32 = 0o377;
const HEXADECIMAL: u32 = 16;
const OCTAL: u32 = 8;
const OCTAL_SIZE: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LetterScope {
	Ascii,
	Every,
	Plain,
}

impl LetterScope {
	pub(crate) const fn digit(self) -> &'static str {
		match self {
			Self::Ascii | Self::Plain => "0-9",
			Self::Every => r"\p{Decimal_Number}",
		}
	}

	pub(crate) fn set(self, letter: char) -> Option<String> {
		let inner = match letter.to_ascii_lowercase() {
			'd' => self.digit(),
			's' => self.space(),
			'w' => self.word(),
			_ => return None,
		};
		let sign = if letter.is_ascii_uppercase() { "^" } else { "" };
		Some(format!("[{sign}{inner}]"))
	}

	pub(crate) const fn space(self) -> &'static str {
		match self {
			Self::Ascii => r"\x{9}-\x{d}\x{20}",
			Self::Every => {
				r"\x{9}-\x{d}\x{1c}-\x{20}\x{85}\x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}"
			}
			Self::Plain => r"\x{9}-\x{d}\x{1c}-\x{20}",
		}
	}

	pub(crate) const fn word(self) -> &'static str {
		match self {
			Self::Ascii | Self::Plain => "0-9A-Za-z_",
			Self::Every => r"\p{L}\p{N}_",
		}
	}
}

pub(crate) fn escaped_letter(reader: &mut RegexReader<'_>, letter: char) -> Result<char, String> {
	match letter {
		'a' => Ok('\u{7}'),
		'f' => Ok('\u{c}'),
		'n' => Ok('\n'),
		'r' => Ok('\r'),
		't' => Ok('\t'),
		'v' => Ok('\u{b}'),
		'x' => numbered(reader, letter, 2),
		'u' => numbered(reader, letter, 4),
		'U' => numbered(reader, letter, 8),
		_ if letter.is_ascii_alphanumeric() => {
			Err(format!("holds '\\{letter}', which has no meaning"))
		}
		_ => Ok(letter),
	}
}

pub(crate) fn octal_letter(reader: &mut RegexReader<'_>, first: char) -> Result<char, String> {
	let digit_text = format!(
		"{first}{rest}",
		rest = reader.digits(OCTAL_SIZE.saturating_sub(1), OCTAL)
	);
	u32::from_str_radix(&digit_text, OCTAL)
		.ok()
		.filter(|&code| code <= BYTE_LIMIT)
		.and_then(char::from_u32)
		.ok_or_else(|| format!("holds '\\{digit_text}', which is no letter"))
}

pub(crate) fn written(letter: char) -> String {
	if letter.is_ascii_alphanumeric() || !letter.is_ascii() {
		letter.to_string()
	} else {
		format!("\\x{{{code:x}}}", code = u32::from(letter))
	}
}

fn numbered(reader: &mut RegexReader<'_>, kind: char, size: usize) -> Result<char, String> {
	let digit_text = reader.digits(size, HEXADECIMAL);
	u32::from_str_radix(&digit_text, HEXADECIMAL)
		.ok()
		.filter(|_| digit_text.len() == size)
		.and_then(char::from_u32)
		.ok_or_else(|| format!("holds '\\{kind}{digit_text}', which is no letter"))
}
