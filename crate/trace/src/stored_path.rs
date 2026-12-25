use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::byte_path::{SEPARATOR, path_buf};

const HEX_LENGTH: usize = 2;
const HEX_RADIX: u32 = 16;
const RAW_BYTE_MARK: char = '\0';

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StoredPath(pub PathBuf);

impl<'de> Deserialize<'de> for StoredPath {
	fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
	where
		D: Deserializer<'de>,
	{
		let text = String::deserialize(deserializer)?;
		path_of(&text)
			.map(Self)
			.ok_or_else(|| D::Error::custom("a raw byte of a path must be 2 hex digits"))
	}
}

impl Serialize for StoredPath {
	fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
	where
		S: Serializer,
	{
		serializer.serialize_str(&text_of(self.0.as_os_str().as_bytes()))
	}
}

pub(crate) fn folder_and_name(path: &Path) -> (String, String) {
	let byte_list = path.as_os_str().as_bytes();
	let length = byte_list
		.iter()
		.rposition(|byte| *byte == SEPARATOR)
		.map_or(0, |at| at.saturating_add(1));
	let (folder, name) = byte_list.split_at_checked(length).unwrap_or_default();
	(text_of(folder), text_of(name))
}

pub(crate) fn path_of(text: &str) -> Option<PathBuf> {
	let mut part_iterator = text.split(RAW_BYTE_MARK);
	let mut byte_list = part_iterator.next()?.as_bytes().to_vec();
	for part in part_iterator {
		let (hex, rest) = part.split_at_checked(HEX_LENGTH)?;
		byte_list.push(u8::from_str_radix(hex, HEX_RADIX).ok()?);
		byte_list.extend_from_slice(rest.as_bytes());
	}
	Some(path_buf(byte_list))
}

fn push_raw(text: &mut String, byte: u8) {
	text.push(RAW_BYTE_MARK);
	text.extend(
		[byte >> 4_u8, byte & 0x0F]
			.into_iter()
			.filter_map(|digit| char::from_digit(u32::from(digit), HEX_RADIX)),
	);
}

fn text_of(byte_list: &[u8]) -> String {
	let mut text = String::with_capacity(byte_list.len());
	for chunk in byte_list.utf8_chunks() {
		for character in chunk.valid().chars() {
			if character == RAW_BYTE_MARK {
				push_raw(&mut text, 0);
			} else {
				text.push(character);
			}
		}
		for byte in chunk.invalid() {
			push_raw(&mut text, *byte);
		}
	}
	text
}
