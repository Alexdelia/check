use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};

const RAW_BYTE_BASE: u32 = 0x0010_FF00;

pub(crate) fn decode(byte_list: &[u8]) -> String {
	let mut text = String::with_capacity(byte_list.len());
	for chunk in byte_list.utf8_chunks() {
		text.push_str(chunk.valid());
		text.extend(chunk.invalid().iter().copied().filter_map(raw_character));
	}
	text
}

pub(crate) fn of_path(path: &Path) -> String {
	decode(path.as_os_str().as_bytes())
}

pub(crate) fn path(text: &str) -> PathBuf {
	if !text.contains(is_raw) {
		return PathBuf::from(text);
	}
	let mut byte_list = Vec::with_capacity(text.len());
	for character in text.chars() {
		match raw_byte(character) {
			Some(byte) => byte_list.push(byte),
			None => {
				byte_list.extend_from_slice(character.encode_utf8(&mut [0_u8; 4]).as_bytes());
			}
		}
	}
	PathBuf::from(OsString::from_vec(byte_list))
}

pub(crate) fn readable(text: &str) -> String {
	text.replace(is_raw, "\u{FFFD}")
}

pub(crate) fn readable_owned(text: String) -> String {
	if text.contains(is_raw) {
		readable(&text)
	} else {
		text
	}
}

fn is_raw(character: char) -> bool {
	raw_byte(character).is_some()
}

fn raw_byte(character: char) -> Option<u8> {
	u32::from(character)
		.checked_sub(RAW_BYTE_BASE)
		.and_then(|offset| u8::try_from(offset).ok())
		.filter(|byte| !byte.is_ascii())
}

fn raw_character(byte: u8) -> Option<char> {
	char::from_u32(RAW_BYTE_BASE.saturating_add(u32::from(byte)))
}
