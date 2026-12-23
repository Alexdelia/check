use std::path::PathBuf;

use crate::byte_text;

const FILE_SCHEME: &str = "file:";
const RADIX: u32 = 16;

pub(crate) fn decoded(uri: &str) -> String {
	if uri.contains(' ') {
		return uri.to_owned();
	}
	let mut byte_list = Vec::with_capacity(uri.len());
	let mut rest = uri;
	while let Some((before, after)) = rest.split_once('%') {
		byte_list.extend_from_slice(before.as_bytes());
		if let Some((byte, left)) = escaped(after) {
			byte_list.push(byte);
			rest = left;
		} else {
			byte_list.push(b'%');
			rest = after;
		}
	}
	byte_list.extend_from_slice(rest.as_bytes());
	byte_text::decode(&byte_list)
}

pub(crate) fn file_path(uri: &str) -> Option<PathBuf> {
	let after = uri.strip_prefix(FILE_SCHEME)?;
	let path = match after.strip_prefix("//") {
		Some(authority) => authority.strip_prefix("localhost").unwrap_or(authority),
		None if after.starts_with('/') => after,
		None => return None,
	};
	Some(byte_text::path(&decoded(path)))
}

fn escaped(text: &str) -> Option<(u8, &str)> {
	let (digits, rest) = text.split_at_checked(2)?;
	let is_hexadecimal = digits.chars().all(|digit| digit.is_digit(RADIX));
	is_hexadecimal
		.then(|| u8::from_str_radix(digits, RADIX).ok())
		.flatten()
		.map(|byte| (byte, rest))
}
