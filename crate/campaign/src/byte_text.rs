use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const ESCAPE: char = '\\';
const HEX: u32 = 16;
const HEX_LENGTH: usize = 2;

#[derive(Clone, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ByteText(pub Vec<u8>);

impl ByteText {
	fn encoded(&self) -> String {
		let mut text = String::with_capacity(self.0.len());
		for chunk in self.0.utf8_chunks() {
			text.push_str(&chunk.valid().replace(ESCAPE, "\\\\"));
			for byte in chunk.invalid() {
				text.push_str("\\x");
				text.extend([byte >> 4_u32, byte & 0x0f].map(hex_digit));
			}
		}
		text
	}

	pub(crate) fn of_path(path: &Path) -> Self {
		Self(path.as_os_str().as_bytes().to_vec())
	}

	pub(crate) fn path(&self) -> PathBuf {
		PathBuf::from(OsString::from_vec(self.0.clone()))
	}

	fn read(text: &str) -> Option<Self> {
		let mut byte_list = Vec::with_capacity(text.len());
		let mut rest = text;
		while let Some((plain, escaped)) = rest.split_once(ESCAPE) {
			byte_list.extend_from_slice(plain.as_bytes());
			if let Some(after) = escaped.strip_prefix(ESCAPE) {
				byte_list.push(b'\\');
				rest = after;
			} else {
				let (code, after) = escaped.strip_prefix('x')?.split_at_checked(HEX_LENGTH)?;
				byte_list.push(u8::from_str_radix(code, HEX).ok()?);
				rest = after;
			}
		}
		byte_list.extend_from_slice(rest.as_bytes());
		Some(Self(byte_list))
	}
}

impl<'source> Deserialize<'source> for ByteText {
	fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
	where
		D: Deserializer<'source>,
	{
		let text = String::deserialize(deserializer)?;
		Self::read(&text).ok_or_else(|| D::Error::custom("a byte is not written as `\\x00`"))
	}
}

impl Serialize for ByteText {
	fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
	where
		S: Serializer,
	{
		serializer.serialize_str(&self.encoded())
	}
}

fn hex_digit(number: u8) -> char {
	char::from_digit(u32::from(number), HEX).unwrap_or('0')
}
