use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use once::Key;

use crate::check_map_file::{exchange, read};

const FILE_NAME: &str = "told.json";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Told {
	pub check_map: BTreeMap<String, BTreeSet<Key>>,
}

impl Told {
	pub fn forget(folder: &Path, check: &str) -> io::Result<()> {
		exchange(
			&folder.join(FILE_NAME),
			check,
			|_: Option<BTreeSet<Key>>| None,
		)
	}

	#[must_use]
	pub fn is_new(&self, check: &str, key: &Key) -> bool {
		self.check_map
			.get(check)
			.is_none_or(|key_set| !key_set.contains(key))
	}

	pub fn keep(folder: &Path, check: &str, key_set: BTreeSet<Key>) -> io::Result<()> {
		exchange(
			&folder.join(FILE_NAME),
			check,
			|_: Option<BTreeSet<Key>>| Some(key_set),
		)
	}

	#[must_use]
	pub fn read(folder: &Path) -> Self {
		Self {
			check_map: read(&folder.join(FILE_NAME)),
		}
	}
}
