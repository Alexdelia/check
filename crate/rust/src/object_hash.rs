use std::fs::{File, Metadata};
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::str;

use once::{ContentHash, Key, KeyEncoder};

use crate::elf::{Section, section_list};

const BUILD_ID: &[u8] = b".note.gnu.build-id";
const COVERAGE_PREFIX: &[u8] = b"__llvm_cov";
const DOMAIN: &str = "check-rust-object";
const FILE_DOMAIN: &str = "check-rust-object-file";
const SEPARATOR: char = ' ';
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ObjectHash {
	pub code: Key,
	pub coverage: Key,
}

impl ObjectHash {
	pub(crate) fn from_memo(memo: &[u8]) -> Option<Self> {
		let (code, coverage) = str::from_utf8(memo).ok()?.split_once(SEPARATOR)?;
		Some(Self {
			code: Key::parse(code)?,
			coverage: Key::parse(coverage)?,
		})
	}

	pub(crate) fn of_file(path: &Path) -> io::Result<Self> {
		let file = File::open(path)?;
		section_list(&file)?.map_or_else(
			|| Self::of_whole(path),
			|found_list| Self::of_section_list(&file, &found_list),
		)
	}

	fn of_section_list(file: &File, section_list: &[Section]) -> io::Result<Self> {
		let mut code = KeyEncoder::new(DOMAIN, VERSION);
		let mut coverage = KeyEncoder::new(DOMAIN, VERSION);
		for section in section_list {
			match section.name.as_slice() {
				name if name.starts_with(COVERAGE_PREFIX) => {
					push_section(&mut coverage, file, section)?;
				}
				name if section.is_allocated() && name != BUILD_ID => {
					push_section(&mut code, file, section)?;
				}
				_ => {}
			}
		}
		Ok(Self {
			code: code.key(),
			coverage: coverage.key(),
		})
	}

	fn of_whole(path: &Path) -> io::Result<Self> {
		let content = ContentHash::of_reader(File::open(path)?)?;
		let mut encoder = KeyEncoder::new(FILE_DOMAIN, VERSION);
		encoder.push_text(&content.to_string());
		let key = encoder.key();
		Ok(Self {
			code: key,
			coverage: key,
		})
	}

	pub(crate) fn to_memo(self) -> Vec<u8> {
		format!(
			"{code}{SEPARATOR}{coverage}",
			code = self.code,
			coverage = self.coverage
		)
		.into_bytes()
	}
}

pub(crate) fn memo_name(path: &Path, metadata: &Metadata) -> Key {
	let mut encoder = KeyEncoder::new("check-rust-object-memo", VERSION);
	encoder.push_byte_list(path.as_os_str().as_bytes());
	for number in [metadata.dev(), metadata.ino(), metadata.size()] {
		encoder.push_byte_list(&number.to_le_bytes());
	}
	for number in [
		metadata.mtime(),
		metadata.mtime_nsec(),
		metadata.ctime(),
		metadata.ctime_nsec(),
	] {
		encoder.push_byte_list(&number.to_le_bytes());
	}
	encoder.key()
}

fn push_section(encoder: &mut KeyEncoder, file: &File, section: &Section) -> io::Result<()> {
	encoder.push_byte_list(&section.name);
	encoder.push_byte_list(&section.size().to_le_bytes());
	encoder.push_byte_list(&section.read(file)?);
	Ok(())
}
