use std::iter::Peekable;
use std::str::Chars;

const HEX_LENGTH: usize = 2;
const HEX_RADIX: u32 = 16;

pub(crate) fn unescaped(text: &str) -> String {
	let mut plain = String::with_capacity(text.len());
	let mut letter_iterator = text.chars().peekable();
	while let Some(letter) = letter_iterator.next() {
		if letter == '\\' {
			plain.extend(escaped(&mut letter_iterator));
		} else {
			plain.push(letter);
		}
	}
	plain
}

fn escaped(letter_iterator: &mut Peekable<Chars<'_>>) -> Option<char> {
	match letter_iterator.next()? {
		'0' => Some('\0'),
		'n' => Some('\n'),
		'r' => Some('\r'),
		't' => Some('\t'),
		'x' => letter_of(
			&letter_iterator
				.by_ref()
				.take(HEX_LENGTH)
				.collect::<String>(),
		),
		'u' => letter_of(
			&letter_iterator
				.by_ref()
				.take_while(|letter| *letter != '}')
				.filter(char::is_ascii_hexdigit)
				.collect::<String>(),
		),
		'\n' => {
			while letter_iterator
				.next_if(|letter| letter.is_whitespace())
				.is_some()
			{}
			None
		}
		other => Some(other),
	}
}

fn letter_of(hex: &str) -> Option<char> {
	char::from_u32(u32::from_str_radix(hex, HEX_RADIX).ok()?)
}
