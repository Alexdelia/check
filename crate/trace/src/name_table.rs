use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;

use crate::is_tool_state;
use crate::listing::kind;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct NameTable(Arc<[(OsString, u8)]>);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FirstListing {
	pub own_name_set: BTreeSet<OsString>,
	pub table: NameTable,
}

impl NameTable {
	pub fn of(folder: &Path) -> io::Result<Self> {
		let mut name_list = Vec::new();
		for found in fs::read_dir(folder)? {
			let entry = found?;
			let name = entry.file_name();
			if !is_tool_state(&name) {
				name_list.push((name, kind(entry.file_type()?)));
			}
		}
		name_list.sort_unstable();
		Ok(Self(name_list.into()))
	}

	fn without(&self, own_name_set: &BTreeSet<OsString>) -> impl Iterator<Item = &(OsString, u8)> {
		self.0
			.iter()
			.filter(|(name, _)| !own_name_set.contains(name))
	}
}

impl FirstListing {
	pub(crate) fn is_still_in(&self, folder: &Path) -> bool {
		NameTable::of(folder).is_ok_and(|now| {
			now.without(&self.own_name_set)
				.eq(self.table.without(&self.own_name_set))
		})
	}
}
