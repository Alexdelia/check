use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::other_root::OtherRoot;
use crate::recording::Recording;
use crate::state::Fingerprint;
use crate::stored_input::StoredInput;
use crate::survey::Survey;
use crate::{Access, Place, Trace};

#[derive(Debug)]
pub(crate) struct RecordedPart {
	pub input_map: BTreeMap<PathBuf, Fingerprint>,
	pub own_set: BTreeSet<PathBuf>,
	pub root: PathBuf,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(into = "StoredInput", try_from = "StoredInput")]
pub struct RecordedInput {
	input_map: BTreeMap<PathBuf, Fingerprint>,
	own_set: BTreeSet<PathBuf>,
	root: PathBuf,
}

impl RecordedInput {
	fn beneath(&self, path: &Path) -> impl Iterator<Item = &Fingerprint> {
		self.input_map
			.range::<Path, _>((Bound::Excluded(path), Bound::Unbounded))
			.take_while(move |entry| entry.0.starts_with(path))
			.map(|entry| entry.1)
	}

	pub fn difference(&self, place: &Place<'_>) -> io::Result<Option<PathBuf>> {
		self.difference_of(place, &|_| true)
	}

	pub fn difference_of(
		&self,
		place: &Place<'_>,
		counts: &dyn Fn(&Path) -> bool,
	) -> io::Result<Option<PathBuf>> {
		let mut survey = Survey::new(place);
		let real_root = survey.real_root().to_path_buf();
		let other = OtherRoot::between(&self.root, &real_root, place);
		for (path, recorded) in self.input_map.iter().filter(|entry| counts(entry.0)) {
			let now = survey.fingerprint(path, recorded.access, &self.own_set)?;
			if !recorded.holds(&now) {
				return Ok(Some(path.clone()));
			}
			if let Some(own) = other.as_ref().and_then(|known| known.counterpart(path))
				&& !recorded.holds(&survey.fingerprint(&own, recorded.access, &self.own_set)?)
			{
				return Ok(Some(own));
			}
		}
		Ok(None)
	}

	pub(crate) fn into_part(self) -> RecordedPart {
		RecordedPart {
			input_map: self.input_map,
			own_set: self.own_set,
			root: self.root,
		}
	}

	fn is_new_entry_of_a_listed_folder(&self, path: &Path) -> bool {
		let mut entry = path;
		while let Some(folder) = entry.parent() {
			match self.input_map.get(folder) {
				Some(known) if known.is_listing() => return !self.own_set.contains(entry),
				Some(known) => return known.access == Access::Absent,
				None if self.was_there(folder) => return false,
				None => entry = folder,
			}
		}
		false
	}

	pub fn new(trace: &Trace, place: &Place<'_>) -> io::Result<Self> {
		Recording::new(trace, place).recorded()
	}

	pub(crate) fn of_part(part: RecordedPart) -> Self {
		Self {
			input_map: part.input_map,
			own_set: part.own_set,
			root: part.root,
		}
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
