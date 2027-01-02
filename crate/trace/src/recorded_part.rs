use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::other_root::OtherRoot;
use crate::state::{Fingerprint, State};
use crate::stored_part::StoredPart;
use crate::survey::Survey;
use crate::used_name::{NameKind, UsedName};
use crate::{Access, Place};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(into = "StoredPart", try_from = "StoredPart")]
pub(crate) struct RecordedPart {
	pub input_map: BTreeMap<UsedName, Fingerprint>,
	pub own_set: BTreeSet<PathBuf>,
	pub root: PathBuf,
}

impl RecordedPart {
	fn beneath(&self, path: &Path) -> impl Iterator<Item = &Fingerprint> {
		self.input_map
			.range((
				Bound::Excluded(UsedName::of_path(path.to_path_buf())),
				Bound::Unbounded,
			))
			.take_while(move |(name, _)| name.kind == NameKind::Path && name.path.starts_with(path))
			.map(|(_, fingerprint)| fingerprint)
	}

	pub(crate) fn changed_list(
		&self,
		place: &Place<'_>,
		counts: &dyn Fn(&Path) -> bool,
		limit: usize,
	) -> io::Result<Vec<PathBuf>> {
		let mut survey = Survey::new(place);
		let real_root = survey.root().real().to_path_buf();
		let other = OtherRoot::between(&self.root, &real_root, place);
		let mut changed_list = Vec::new();
		for (name, recorded) in &self.input_map {
			if changed_list.len() >= limit {
				break;
			}
			if name.kind == NameKind::Path && !counts(&name.path) {
				continue;
			}
			let now = self.now(name, recorded, &mut survey)?;
			if !recorded.holds(&now) {
				changed_list.push(name.path.clone());
				continue;
			}
			let counterpart = other
				.as_ref()
				.filter(|_| name.kind == NameKind::Path)
				.and_then(|known| known.counterpart(&name.path));
			if let Some(own) = counterpart {
				let own_name = UsedName::of_path(own);
				let beside = self.now(&own_name, recorded, &mut survey)?;
				if !recorded.holds(&beside) {
					changed_list.push(own_name.path);
				}
			}
		}
		Ok(changed_list)
	}

	fn is_new_entry_of_a_listed_folder(&self, path: &Path) -> bool {
		let mut entry = path;
		while let Some(folder) = entry.parent() {
			match self.of_path(folder) {
				Some(known) if known.is_listing() => return !self.own_set.contains(entry),
				Some(known) => return known.access == Access::Absent,
				None if self.was_there(folder) => return false,
				None => entry = folder,
			}
		}
		false
	}

	pub(crate) fn joined(mut self, other: Self) -> Option<Self> {
		if self.input_map.is_empty() {
			return Some(other);
		}
		if !other.input_map.is_empty() && self.root != other.root {
			return None;
		}
		for (name, seen) in other.input_map {
			match self.input_map.entry(name) {
				Entry::Occupied(mut known) => {
					let fuller = known.get().fuller(&seen)?.clone();
					drop(known.insert(fuller));
				}
				Entry::Vacant(free) => {
					let _: &mut Fingerprint = free.insert(seen);
				}
			}
		}
		self.own_set.extend(other.own_set);
		Some(self)
	}

	fn now(
		&self,
		name: &UsedName,
		recorded: &Fingerprint,
		survey: &mut Survey<'_>,
	) -> io::Result<Fingerprint> {
		if recorded.state == State::Link {
			Ok(survey.link(name))
		} else {
			survey.fingerprint(name, recorded.access, &self.own_set)
		}
	}

	pub(crate) fn of(
		input_map: BTreeMap<UsedName, Fingerprint>,
		own_set: &BTreeSet<PathBuf>,
		survey: &mut Survey<'_>,
	) -> Self {
		let listed_set: BTreeSet<PathBuf> = input_map
			.iter()
			.filter(|(_, fingerprint)| fingerprint.is_listing())
			.filter_map(|(name, _)| survey.absolute(name))
			.collect::<Vec<_>>()
			.iter()
			.map(|folder| survey.real_folder(folder))
			.collect();
		let root = survey.root().real().to_path_buf();
		let is_listed = |own: &&PathBuf| {
			root.join(own)
				.parent()
				.is_some_and(|folder| listed_set.contains(folder))
		};
		Self {
			input_map,
			own_set: own_set.iter().filter(is_listed).cloned().collect(),
			root,
		}
	}

	fn of_path(&self, path: &Path) -> Option<&Fingerprint> {
		self.input_map.get(&UsedName::of_path(path.to_path_buf()))
	}

	pub(crate) fn touches(&self, path: &Path) -> bool {
		self.of_path(path).is_some()
			|| self.beneath(path).next().is_some()
			|| self.is_new_entry_of_a_listed_folder(path)
	}

	fn was_there(&self, folder: &Path) -> bool {
		self.beneath(folder)
			.any(|fingerprint| fingerprint.access != Access::Absent)
	}
}
