use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

pub(crate) const LONGEST_LINK_CHAIN: usize = 40;

#[derive(Clone, Debug, Default)]
pub(crate) struct Way {
	pub end: PathBuf,
	pub is_guessed: bool,
	pub link_set: BTreeSet<PathBuf>,
}

#[derive(Debug, Default)]
pub(crate) struct WayTable {
	folder_map: BTreeMap<PathBuf, Way>,
}

impl Way {
	fn above(self) -> Self {
		let end = self.end.parent().unwrap_or(&self.end).to_path_buf();
		Self {
			is_guessed: self.is_guessed || !self.end.is_dir(),
			end,
			..self
		}
	}

	fn after(mut self, link: PathBuf, before: Self) -> Self {
		let _: bool = self.link_set.insert(link);
		self.link_set.extend(before.link_set);
		self.is_guessed |= before.is_guessed;
		self
	}

	fn into_entry(self, name: &Path) -> Self {
		Self {
			end: self.end.join(name),
			..self
		}
	}
}

impl WayTable {
	fn folder(&mut self, folder: &Path, link_budget: &mut usize) -> Way {
		if let Some(known) = self.folder_map.get(folder) {
			return known.clone();
		}
		let way = self.walked(folder, link_budget);
		if *link_budget > 0 {
			drop(self.folder_map.insert(folder.to_path_buf(), way.clone()));
		}
		way
	}

	pub(crate) fn through(&mut self, path: &Path) -> Way {
		self.walked(path, &mut LONGEST_LINK_CHAIN.clone())
	}

	pub(crate) fn through_folder(&mut self, folder: &Path) -> Way {
		self.folder(folder, &mut LONGEST_LINK_CHAIN.clone())
	}

	pub(crate) fn to_entry(&mut self, path: &Path) -> Way {
		match (path.parent(), path.file_name()) {
			(Some(folder), Some(name)) => self.through_folder(folder).into_entry(name.as_ref()),
			(None, _) | (_, None) => self.through_folder(path),
		}
	}

	fn walked(&mut self, path: &Path, link_budget: &mut usize) -> Way {
		let (Some(folder), Some(last)) = (path.parent(), path.components().next_back()) else {
			return Way {
				end: path.to_path_buf(),
				..Way::default()
			};
		};
		let before = self.folder(folder, link_budget);
		let Component::Normal(name) = last else {
			return before.above();
		};
		let entry = before.end.join(name);
		let Some(left) = link_budget.checked_sub(1) else {
			return before.into_entry(name.as_ref());
		};
		let Ok(target) = fs::read_link(&entry) else {
			return before.into_entry(name.as_ref());
		};
		*link_budget = left;
		self.walked(&before.end.join(target), link_budget)
			.after(entry, before)
	}
}
