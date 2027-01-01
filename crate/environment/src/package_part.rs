use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use jiff::Timestamp;

use crate::FoundEnvironment;
use crate::environment_text::environment_text;
use crate::folder_label::folder_label;
use crate::memo::Memo;
use crate::python_library::real_list;
use crate::python_package::package_folder_list;

const PREFIX: &str = "packages ";

pub(crate) type LibraryReader = fn(&Path, Timestamp) -> String;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PackagePart {
	found_list: Vec<FoundEnvironment>,
	library_list: Vec<PathBuf>,
	root: PathBuf,
}

impl PackagePart {
	pub(crate) fn difference(
		&self,
		part_map: &BTreeMap<String, String>,
		memo: Memo<'_>,
		read: LibraryReader,
	) -> Option<String> {
		let after = self.text_map(memo, read);
		let is_moved = |name: &&String| part_map.get(*name) != after.get(*name);
		part_map
			.keys()
			.filter(|name| name.starts_with(PREFIX))
			.chain(after.keys())
			.find(is_moved)
			.map(|name| name.strip_prefix(PREFIX).unwrap_or(name).to_owned())
	}

	pub(crate) const fn new(
		root: PathBuf,
		found_list: Vec<FoundEnvironment>,
		library_list: Vec<PathBuf>,
	) -> Self {
		Self {
			found_list,
			library_list,
			root,
		}
	}

	pub(crate) fn text_map(&self, memo: Memo<'_>, read: LibraryReader) -> BTreeMap<String, String> {
		let found = self
			.found_list
			.iter()
			.map(|found| (found.root.clone(), environment_text(found, memo, read)));
		let library = real_list(self.library_list.iter().cloned())
			.into_iter()
			.filter(|library| !package_folder_list(library).is_empty())
			.map(|library| {
				let text = read(&library, memo.now);
				(library, text)
			});
		found
			.chain(library)
			.map(|(folder, text)| {
				let label = folder_label(&folder, &self.root);
				(format!("{PREFIX}{label}"), text)
			})
			.collect()
	}
}
