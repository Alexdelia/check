use std::ffi::OsString;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Order<'word> {
	pub folder: &'word Path,
	pub unit: u64,
}

impl<'word> Order<'word> {
	pub(crate) const LENGTH: usize = 2;

	pub(crate) fn read(word_list: &'word [OsString]) -> Option<Self> {
		let [folder, unit] = word_list else {
			return None;
		};
		Some(Self {
			folder: Path::new(folder),
			unit: unit.to_str()?.parse().ok()?,
		})
	}

	#[must_use]
	pub fn word_list(&self) -> Vec<OsString> {
		vec![
			OsString::from(self.folder),
			OsString::from(self.unit.to_string()),
		]
	}
}
