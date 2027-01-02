use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::known_trace::known_trace;
use crate::recorded_part::RecordedPart;
use crate::recording::Recording;
use crate::state::{Fingerprint, State};
use crate::used_name::{NameKind, UsedName};
use crate::{Access, ChangedName, EnvironmentPart, Place, Trace};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordedInput {
	environment: RecordedPart,
	tree: RecordedPart,
}

impl RecordedInput {
	fn access(&self, name: &UsedName) -> Option<Access> {
		[&self.tree, &self.environment]
			.iter()
			.find_map(|part| part.input_map.get(name))
			.map(|known| known.access)
	}

	pub fn changed_list(&self, place: &Place<'_>) -> io::Result<Vec<PathBuf>> {
		self.changed_list_of(place, &|_| true, usize::MAX)
			.map(|name_list| name_list.into_iter().map(|name| name.path).collect())
	}

	fn changed_list_of(
		&self,
		place: &Place<'_>,
		counts: &dyn Fn(&Path) -> bool,
		limit: usize,
	) -> io::Result<Vec<UsedName>> {
		let mut changed_list = self.tree.changed_list(place, counts, limit)?;
		let left = limit.saturating_sub(changed_list.len());
		changed_list.extend(self.environment.changed_list(place, counts, left)?);
		Ok(changed_list)
	}

	pub fn changed_name_list(&self, place: &Place<'_>) -> io::Result<Vec<ChangedName>> {
		self.changed_list_of(place, &|_| true, usize::MAX)
			.map(|name_list| {
				name_list
					.into_iter()
					.map(|name| {
						if self.is_repository_state(&name) {
							ChangedName::Repository
						} else {
							let access = self.access(&name);
							ChangedName::new(name, access)
						}
					})
					.collect()
			})
	}

	pub fn difference(&self, place: &Place<'_>) -> io::Result<Option<PathBuf>> {
		self.difference_of(place, &|_| true)
	}

	pub fn difference_of(
		&self,
		place: &Place<'_>,
		counts: &dyn Fn(&Path) -> bool,
	) -> io::Result<Option<PathBuf>> {
		self.changed_list_of(place, counts, 1)
			.map(|changed_list| changed_list.into_iter().next().map(|name| name.path))
	}

	fn input_list(&self) -> impl Iterator<Item = (&UsedName, &Fingerprint)> {
		self.tree
			.input_map
			.iter()
			.chain(&self.environment.input_map)
	}

	fn is_repository_state(&self, name: &UsedName) -> bool {
		[&self.tree, &self.environment].iter().any(|part| {
			part.input_map
				.get(name)
				.is_some_and(|known| matches!(known.state, State::Repository(_)))
		})
	}

	pub fn new(trace: &Trace, place: &Place<'_>) -> io::Result<Self> {
		let (tree, environment) = Recording::new(trace, place).recorded()?;
		Ok(Self { environment, tree })
	}

	pub fn of_path_list(path_list: &[(PathBuf, Access)], place: &Place<'_>) -> io::Result<Self> {
		Self::new(&known_trace(path_list, place.root), place)
	}

	pub fn path_list(&self) -> impl Iterator<Item = (&Path, Access)> {
		self.input_list()
			.filter(|(name, _)| name.kind == NameKind::Path)
			.map(|(name, fingerprint)| (name.path.as_path(), fingerprint.access))
	}

	#[must_use]
	pub fn split(self) -> (Self, EnvironmentPart) {
		let tree = Self {
			environment: RecordedPart::default(),
			tree: self.tree,
		};
		(tree, EnvironmentPart::new(self.environment))
	}

	#[must_use]
	pub fn touches(&self, path: &Path) -> bool {
		self.tree.touches(path) || self.environment.touches(path)
	}

	#[must_use]
	pub fn with_refused<List>(mut self, address_list: List) -> Self
	where
		List: IntoIterator<Item = OsString>,
	{
		self.environment
			.input_map
			.extend(address_list.into_iter().map(|address| {
				(
					UsedName::new(NameKind::Address, address.into()),
					Fingerprint::new(Access::Stat, State::Refused),
				)
			}));
		self
	}
}
