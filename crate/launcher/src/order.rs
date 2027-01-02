use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::extent::Extent;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Order<'word> {
	pub extent: Extent,
	pub folder: &'word Path,
	pub unit: u64,
}

impl<'word> Order<'word> {
	pub(crate) fn read(word_list: &'word [OsString]) -> Option<Self> {
		let (folder, unit, extent) = match word_list {
			[folder, unit] => (folder, unit, Extent::Usual),
			[folder, unit, word] => (folder, unit, Extent::read(word)?),
			_ => return None,
		};
		Some(Self {
			extent,
			folder: Path::new(folder),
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
		.chain(self.extent.word().map(OsString::from))
		.collect()
	}
}

fn number(word: &OsStr) -> Option<u64> {
	word.to_str()?.parse().ok()
}
