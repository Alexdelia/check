use std::borrow::Cow;

use crate::node::Node;
use crate::scalar::Scalar;

const HEXADECIMAL: (&str, u32) = ("0x", 16);
const OCTAL: (&str, u32) = ("0o", 8);

#[derive(Debug, Eq, Hash, PartialEq)]
pub(crate) enum KeyName<'text> {
	Flag(bool),
	Merge,
	Null,
	Number(String),
	Text(Cow<'text, str>),
	Word(Cow<'text, str>),
}

impl<'text> KeyName<'text> {
	pub(crate) fn of(scalar: Scalar<'text>) -> Self {
		if scalar.is_merge {
			return Self::Merge;
		}
		if !scalar.is_word {
			return Self::Text(scalar.text);
		}
		match (&*scalar.text, scalar.node) {
			("FALSE" | "False" | "false", _) => Self::Flag(false),
			("TRUE" | "True" | "true", _) => Self::Flag(true),
			(_, Node::Null) => Self::Null,
			(text, node) => number(text).map_or_else(
				|| {
					if matches!(node, Node::Text(_)) {
						Self::Text(scalar.text.clone())
					} else {
						Self::Word(scalar.text.clone())
					}
				},
				Self::Number,
			),
		}
	}
}

fn fraction(text: &str) -> Option<String> {
	let is_plain = text
		.bytes()
		.all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-'));
	let value: f64 = text.parse().ok().filter(|_| is_plain)?;
	value.is_finite().then(|| value.to_string())
}

fn number(text: &str) -> Option<String> {
	let in_other_base = [HEXADECIMAL, OCTAL]
		.into_iter()
		.find_map(|(sign, base)| Some((text.strip_prefix(sign)?, base)));
	if let Some((digit_list, base)) = in_other_base {
		return i128::from_str_radix(digit_list, base)
			.ok()
			.map(|value| value.to_string());
	}
	let unsigned = text.trim_start_matches(['+', '-']);
	let has_leading_zero = unsigned.len() > 1 && unsigned.bytes().all(|byte| byte.is_ascii_digit());
	if has_leading_zero && unsigned.starts_with('0') {
		return None;
	}
	text.parse::<i128>()
		.map_or_else(|_| fraction(text), |value| Some(value.to_string()))
}
