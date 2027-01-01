use std::ffi::{OsStr, OsString};
use std::path::Path;

const MARKED: &str = "marked";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Order<'word> {
	pub folder: &'word Path,
	pub is_marked: bool,
	pub unit: u64,
}

impl<'word> Order<'word> {
	pub(crate) fn read(word_list: &'word [OsString]) -> Option<Self> {
		let (folder, unit, is_marked) = match word_list {
			[folder, unit] => (folder, unit, false),
			[folder, unit, mark] if mark == MARKED => (folder, unit, true),
			_ => return None,
		};
		Some(Self {
			folder: Path::new(folder),
			is_marked,
			unit: number(unit)?,
		})
	}

	#[must_use]
	pub fn word_list(&self) -> Vec<OsString> {
		[
			OsString::from(self.folder),
			OsString::from(self.unit.to_string()),
		]
		.into_iter()
		.chain(self.is_marked.then(|| OsString::from(MARKED)))
		.collect()
	}
}

fn number(word: &OsStr) -> Option<u64> {
	word.to_str()?.parse().ok()
}
