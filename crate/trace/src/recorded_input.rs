use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::recording::Recording;
use crate::state::Fingerprint;
use crate::stored_input::StoredInput;
use crate::survey::Survey;
use crate::{Access, Place, Trace};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(into = "StoredInput", try_from = "StoredInput")]
pub struct RecordedInput {
	input_map: BTreeMap<PathBuf, Fingerprint>,
	own_set: BTreeSet<PathBuf>,
}

impl RecordedInput {
	fn beneath(&self, path: &Path) -> impl Iterator<Item = &Fingerprint> {
		self.input_map
			.range::<Path, _>((Bound::Excluded(path), Bound::Unbounded))
			.take_while(move |entry| entry.0.starts_with(path))
			.map(|entry| entry.1)
	}

	pub fn difference(&self, place: &Place<'_>) -> io::Result<Option<PathBuf>> {
		let mut survey = Survey::new(place);
		for (path, recorded) in &self.input_map {
			let now = survey.fingerprint(path, recorded.access, &self.own_set)?;
			if now != *recorded {
				return Ok(Some(path.clone()));
			}
		}
		Ok(None)
	}

	pub(crate) fn into_part(self) -> (BTreeMap<PathBuf, Fingerprint>, BTreeSet<PathBuf>) {
		(self.input_map, self.own_set)
	}

	fn is_new_entry_of_a_listed_folder(&self, path: &Path) -> bool {
		let mut entry = path;
		while let Some(folder) = entry.parent() {
			let access = self
				.input_map
				.get(folder)
				.map(|fingerprint| fingerprint.access);
			match access {
				Some(Access::Absent) => return true,
				Some(Access::List) => return !self.own_set.contains(entry),
				Some(Access::Read | Access::Stat) => return false,
				None if self.was_there(folder) => return false,
				None => entry = folder,
			}
		}
		false
	}

	pub fn new(trace: &Trace, place: &Place<'_>) -> io::Result<Self> {
		Recording::new(trace, place).recorded()
	}

	pub(crate) const fn of_part(
		input_map: BTreeMap<PathBuf, Fingerprint>,
		own_set: BTreeSet<PathBuf>,
	) -> Self {
		Self { input_map, own_set }
	}

	pub fn path_list(&self) -> impl Iterator<Item = (&Path, Access)> {
		self.input_map
			.iter()
			.map(|(path, fingerprint)| (path.as_path(), fingerprint.access))
	}

	#[must_use]
	pub fn touches(&self, path: &Path) -> bool {
		self.input_map.contains_key(path)
			|| self.beneath(path).next().is_some()
			|| self.is_new_entry_of_a_listed_folder(path)
	}

	fn was_there(&self, folder: &Path) -> bool {
		self.beneath(folder)
			.any(|fingerprint| fingerprint.access != Access::Absent)
	}
}
