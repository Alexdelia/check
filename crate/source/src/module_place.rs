use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use crate::module_walk::SourceTree;
use crate::{InlineModule, ModuleItem};

const MODULE_FILE: &str = "mod.rs";
const RUST_EXTENSION: &str = ".rs";

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct ModulePlace {
	pub folder: PathBuf,
	pub relative: Option<String>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct PlacedFile {
	pub path: PathBuf,
	pub place: ModulePlace,
}

#[derive(Debug, Default)]
pub(crate) struct FoundModule {
	pub file_list: Vec<PlacedFile>,
	pub is_refused: bool,
}

impl ModulePlace {
	fn default_list(&self, name: &str, tree: &dyn SourceTree) -> Vec<PlacedFile> {
		let near = self
			.relative
			.as_ref()
			.map(|relative| self.folder.join(relative));
		near.into_iter()
			.chain([self.folder.clone()])
			.map(|folder| default_list_in(&folder, name, tree))
			.find(|found| !found.is_empty())
			.unwrap_or_default()
	}

	fn entered(&self, folder: &InlineModule, tree: &dyn SourceTree) -> Option<Self> {
		let name = match folder {
			InlineModule::Name(name) => name,
			InlineModule::Path(path) => {
				return Some(Self {
					folder: joined(&self.folder, Path::new(path), tree)?,
					relative: None,
				});
			}
		};
		let mut inner = self.folder.clone();
		if let Some(relative) = &self.relative {
			inner.push(relative);
			if tree.holds_folder(&inner) && !holds_any(tree, &inner.join(name)) {
				return Some(Self {
					folder: inner,
					relative: None,
				});
			}
		}
		Some(Self {
			folder: inner.join(name),
			relative: None,
		})
	}

	pub(crate) fn found(&self, item: &ModuleItem, tree: &dyn SourceTree) -> FoundModule {
		let mut place = self.clone();
		for folder in &item.folder_list {
			let Some(inner) = place.entered(folder, tree) else {
				return FoundModule::default();
			};
			place = inner;
		}
		if let Some(path) = &item.path {
			let named = place.named_list(path, tree);
			return FoundModule {
				is_refused: named.is_none(),
				file_list: named.unwrap_or_default(),
			};
		}
		let named_list: Vec<Vec<PlacedFile>> = item
			.conditional_path_list
			.iter()
			.filter_map(|path| place.named_list(path, tree))
			.collect();
		let default_list = place.default_list(&item.name, tree);
		FoundModule {
			is_refused: named_list.is_empty() && default_list.len() != 1,
			file_list: named_list
				.into_iter()
				.flatten()
				.chain(default_list)
				.collect(),
		}
	}

	fn named_list(&self, path: &str, tree: &dyn SourceTree) -> Option<Vec<PlacedFile>> {
		let Some(whole) = joined(&self.folder, Path::new(path), tree) else {
			return tree
				.holds_ignored_file(&self.folder.join(path))
				.then(Vec::new);
		};
		let is_there = tree.holds_file(&whole) || tree.holds_ignored_file(&whole);
		is_there.then(|| {
			vec![PlacedFile {
				place: Self {
					folder: whole.parent().unwrap_or(&whole).to_path_buf(),
					relative: None,
				},
				path: whole,
			}]
		})
	}
}

impl PlacedFile {
	pub(crate) fn root(root: &Path, tree: &dyn SourceTree) -> Self {
		let path = tree.real_path(root);
		let folder = path.parent().unwrap_or(&path).to_path_buf();
		let relative = path
			.file_stem()
			.and_then(OsStr::to_str)
			.filter(|stem| tree.holds_folder(&folder.join(stem)))
			.map(str::to_owned);
		Self {
			path,
			place: ModulePlace { folder, relative },
		}
	}

	pub(crate) fn settled(self, tree: &dyn SourceTree) -> Self {
		Self {
			path: tree.real_path(&self.path),
			place: ModulePlace {
				folder: tree.real_path(&self.place.folder),
				relative: self.place.relative,
			},
		}
	}
}

fn default_list_in(folder: &Path, name: &str, tree: &dyn SourceTree) -> Vec<PlacedFile> {
	let beside = PlacedFile {
		path: folder.join(format!("{name}{RUST_EXTENSION}")),
		place: ModulePlace {
			folder: folder.to_path_buf(),
			relative: Some(name.to_owned()),
		},
	};
	let inner = folder.join(name);
	let inside = PlacedFile {
		path: inner.join(MODULE_FILE),
		place: ModulePlace {
			folder: inner,
			relative: None,
		},
	};
	let (listed_list, other_list): (Vec<PlacedFile>, Vec<PlacedFile>) = [beside, inside]
		.into_iter()
		.partition(|found| tree.holds_file(&found.path));
	if !listed_list.is_empty() {
		return listed_list;
	}
	other_list
		.into_iter()
		.filter(|found| tree.holds_ignored_file(&found.path))
		.collect()
}

fn holds_any(tree: &dyn SourceTree, path: &Path) -> bool {
	tree.holds_file(path) || tree.holds_folder(path)
}

fn joined(folder: &Path, path: &Path, tree: &dyn SourceTree) -> Option<PathBuf> {
	let mut whole = folder.to_path_buf();
	for component in path.components() {
		match component {
			Component::CurDir => {}
			Component::Normal(name) => whole.push(name),
			Component::ParentDir => {
				whole = tree.real_path(&whole);
				if !whole.pop() {
					return None;
				}
			}
			Component::Prefix(_) | Component::RootDir => return None,
		}
	}
	Some(whole)
}
