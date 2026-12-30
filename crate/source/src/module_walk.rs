use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use crate::{InlineModule, ModuleItem, ModuleOutline};

const MODULE_FILE: &str = "mod.rs";
const RUST_EXTENSION: &str = ".rs";

pub trait SourceTree {
	fn holds_file(&self, path: &Path) -> bool;

	fn holds_folder(&self, path: &Path) -> bool;

	fn holds_ignored_file(&self, path: &Path) -> bool;

	fn outline(&self, path: &Path) -> Option<Rc<ModuleOutline>>;

	fn real_path(&self, path: &Path) -> PathBuf;
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Place {
	folder: PathBuf,
	relative: Option<String>,
}

#[derive(Debug)]
struct Waiting {
	outline: Rc<ModuleOutline>,
	place: Rc<Place>,
	position: usize,
}

struct Walk<'walk> {
	first_map: HashMap<(PathBuf, PathBuf), Option<String>>,
	found_set: BTreeSet<PathBuf>,
	has_second_way: bool,
	is_exact: bool,
	seen_set: HashSet<(PathBuf, Place)>,
	tree: &'walk dyn SourceTree,
	waiting_list: Vec<Waiting>,
}

struct Found {
	path: PathBuf,
	place: Place,
}

impl Place {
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
}

impl<'walk> Walk<'walk> {
	fn default_list(&self, place: &Place, name: &str) -> Vec<Found> {
		let near = place
			.relative
			.as_ref()
			.map(|relative| place.folder.join(relative));
		near.into_iter()
			.chain([place.folder.clone()])
			.map(|folder| self.default_list_in(&folder, name))
			.find(|found| !found.is_empty())
			.unwrap_or_default()
	}

	fn default_list_in(&self, folder: &Path, name: &str) -> Vec<Found> {
		let beside = Found {
			path: folder.join(format!("{name}{RUST_EXTENSION}")),
			place: Place {
				folder: folder.to_path_buf(),
				relative: Some(name.to_owned()),
			},
		};
		let inner = folder.join(name);
		let inside = Found {
			path: inner.join(MODULE_FILE),
			place: Place {
				folder: inner,
				relative: None,
			},
		};
		let (listed_list, other_list): (Vec<Found>, Vec<Found>) = [beside, inside]
			.into_iter()
			.partition(|found| self.tree.holds_file(&found.path));
		if !listed_list.is_empty() {
			return listed_list;
		}
		other_list
			.into_iter()
			.filter(|found| self.tree.holds_ignored_file(&found.path))
			.collect()
	}

	fn enter(&mut self, found: Found, is_root: bool) {
		let real = self.tree.real_path(&found.path);
		let place = Place {
			folder: self.tree.real_path(&found.place.folder),
			relative: found.place.relative,
		};
		if !self.is_first_way(&real, &place) && self.is_exact {
			return;
		}
		let state = (real.clone(), place.clone());
		if self.seen_set.contains(&state) {
			return;
		}
		let Some(outline) = self.tree.outline(&real) else {
			self.keep(real);
			return;
		};
		if outline.is_skipped && !is_root {
			return;
		}
		let _: bool = self.seen_set.insert(state);
		if !outline.is_skipped {
			self.keep(real);
		}
		let shared = Rc::new(place);
		self.waiting_list
			.extend((0..outline.item_list.len()).rev().map(|position| Waiting {
				outline: Rc::clone(&outline),
				place: Rc::clone(&shared),
				position,
			}));
	}

	fn file_list(&self, item: &ModuleItem, base: &Place) -> Vec<Found> {
		let mut place = base.clone();
		for folder in &item.folder_list {
			let Some(inner) = place.entered(folder, self.tree) else {
				return Vec::new();
			};
			place = inner;
		}
		if let Some(path) = &item.path {
			return self.named(&place, path).into_iter().collect();
		}
		let mut found_list: Vec<Found> = item
			.conditional_path_list
			.iter()
			.filter_map(|path| self.named(&place, path))
			.collect();
		found_list.extend(self.default_list(&place, &item.name));
		found_list
	}

	fn is_first_way(&mut self, real: &Path, place: &Place) -> bool {
		let key = (real.to_path_buf(), place.folder.clone());
		let first = self
			.first_map
			.entry(key)
			.or_insert_with(|| place.relative.clone());
		let is_first = *first == place.relative;
		self.has_second_way |= !is_first;
		is_first
	}

	fn keep(&mut self, path: PathBuf) {
		if self.tree.holds_file(&path) {
			let _: bool = self.found_set.insert(path);
		}
	}

	fn named(&self, place: &Place, path: &str) -> Option<Found> {
		let whole = joined(&place.folder, Path::new(path), self.tree)?;
		let is_there = self.tree.holds_file(&whole) || self.tree.holds_ignored_file(&whole);
		is_there.then(|| Found {
			place: Place {
				folder: whole.parent().unwrap_or(&whole).to_path_buf(),
				relative: None,
			},
			path: whole,
		})
	}

	fn new(tree: &'walk dyn SourceTree, is_exact: bool) -> Self {
		Self {
			first_map: HashMap::new(),
			found_set: BTreeSet::new(),
			has_second_way: false,
			is_exact,
			seen_set: HashSet::new(),
			tree,
			waiting_list: Vec::new(),
		}
	}

	fn walk(&mut self, root: &Path) {
		self.first_map.clear();
		self.enter(root_file(root, self.tree), true);
		while let Some(waiting) = self.waiting_list.pop() {
			let Some(item) = waiting.outline.item_list.get(waiting.position) else {
				continue;
			};
			for found in self.file_list(item, &waiting.place).into_iter().rev() {
				self.enter(found, false);
			}
		}
	}
}

pub fn module_file_set<'root, I>(root_iterator: I, tree: &dyn SourceTree) -> BTreeSet<PathBuf>
where
	I: IntoIterator<Item = &'root Path>,
{
	let root_list: Vec<&Path> = root_iterator.into_iter().collect();
	let mut shared = Walk::new(tree, false);
	for root in &root_list {
		shared.walk(root);
	}
	if !shared.has_second_way {
		return shared.found_set;
	}
	root_list
		.into_iter()
		.flat_map(|root| {
			let mut own = Walk::new(tree, true);
			own.walk(root);
			own.found_set
		})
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

fn root_file(root: &Path, tree: &dyn SourceTree) -> Found {
	let path = tree.real_path(root);
	let folder = path.parent().unwrap_or(&path).to_path_buf();
	let relative = path
		.file_stem()
		.and_then(OsStr::to_str)
		.filter(|stem| tree.holds_folder(&folder.join(stem)))
		.map(str::to_owned);
	Found {
		path,
		place: Place { folder, relative },
	}
}
