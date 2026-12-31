use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::ops::Bound;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use source::{ModuleOutline, SourceTree};

use crate::manifest::MANIFEST;
use crate::outline_memory::outline_list;
use crate::project_view::ProjectView;
use crate::relative_path::resolved;

const RUST_EXTENSION: &str = "rs";

pub(crate) struct ListedSource<'view, 'project> {
	outline_map: HashMap<&'project Path, Rc<ModuleOutline>>,
	path_set: HashSet<&'project Path>,
	project: &'view ProjectView<'project>,
	read_map: RefCell<HashMap<PathBuf, Option<Rc<ModuleOutline>>>>,
	real_folder_map: RefCell<HashMap<PathBuf, PathBuf>>,
	sorted_set: BTreeSet<&'project Path>,
}

impl<'view, 'project> ListedSource<'view, 'project> {
	pub(crate) fn below(&self, folder: &Path) -> impl Iterator<Item = &'project Path> {
		self.sorted_set
			.range::<Path, _>((Bound::Included(folder), Bound::Unbounded))
			.copied()
			.take_while(move |path| path.starts_with(folder))
	}

	pub(crate) fn disk_name_list(&self, folder: &Path) -> Vec<OsString> {
		self.project.disk_name_list(&self.real_path(folder))
	}

	pub(crate) fn holds_manifest(&self, folder: &Path) -> bool {
		self.holds_file(&folder.join(MANIFEST))
	}

	pub(crate) fn is_link(&self, path: &Path) -> bool {
		self.project.own_path(path).is_some()
	}

	pub(crate) fn new(project: &'view ProjectView<'project>) -> Option<Self> {
		let listing = project.listing()?;
		let source_list: Vec<&Path> = listing
			.path_list
			.iter()
			.copied()
			.filter(|path| is_rust(path))
			.collect();
		let outline_map = source_list
			.iter()
			.copied()
			.zip(outline_list(
				&listing,
				project.memory(),
				&source_list,
				|path| project.own_path(path).is_some(),
			))
			.filter_map(|(path, outline)| Some((path, Rc::new(outline?))))
			.collect();
		Some(Self {
			read_map: RefCell::new(HashMap::new()),
			outline_map,
			path_set: listing.path_list.iter().copied().collect(),
			project,
			real_folder_map: RefCell::new(HashMap::new()),
			sorted_set: listing.path_list.iter().copied().collect(),
		})
	}

	pub(crate) fn reaches(&self, path: &Path) -> bool {
		self.holds_file(path) || self.holds_ignored_file(path)
	}

	fn read_outline(&self, path: &Path) -> Option<Rc<ModuleOutline>> {
		if let Some(known) = self.read_map.borrow().get(path) {
			return known.clone();
		}
		let content = self.project.read(path).ok().flatten();
		let outline = content.map(|text| Rc::new(ModuleOutline::of(&text)));
		drop(
			self.read_map
				.borrow_mut()
				.insert(path.to_path_buf(), outline.clone()),
		);
		outline
	}

	fn real_folder(&self, folder: &Path) -> PathBuf {
		if let Some(known) = self.real_folder_map.borrow().get(folder) {
			return known.clone();
		}
		let real = self.target(folder).unwrap_or_else(|| folder.to_path_buf());
		drop(
			self.real_folder_map
				.borrow_mut()
				.insert(folder.to_path_buf(), real.clone()),
		);
		real
	}

	pub(crate) fn rust_file_list(&self, folder: &Path) -> impl Iterator<Item = &'project Path> {
		self.below(folder).filter(|path| is_rust(path))
	}

	fn target(&self, path: &Path) -> Option<PathBuf> {
		resolved(Path::new(""), &self.project.own_path(path)?)
	}
}

impl SourceTree for ListedSource<'_, '_> {
	fn holds_file(&self, path: &Path) -> bool {
		self.path_set.contains(self.real_path(path).as_path())
	}

	fn holds_folder(&self, path: &Path) -> bool {
		let real = self.real_path(path);
		self.below(&real).any(|inside| inside != real)
			|| !self.project.disk_name_list(&real).is_empty()
	}

	fn holds_ignored_file(&self, path: &Path) -> bool {
		self.read_outline(&self.real_path(path)).is_some()
	}

	fn outline(&self, path: &Path) -> Option<Rc<ModuleOutline>> {
		self.outline_map
			.get(path)
			.cloned()
			.or_else(|| self.read_outline(path))
	}

	fn real_path(&self, path: &Path) -> PathBuf {
		let whole = match (path.parent(), path.file_name()) {
			(Some(folder), Some(name)) => self.real_folder(folder).join(name),
			_ => path.to_path_buf(),
		};
		if self.path_set.contains(whole.as_path()) {
			return self.target(&whole).unwrap_or(whole);
		}
		whole
	}
}

fn is_rust(path: &Path) -> bool {
	path.extension() == Some(OsStr::new(RUST_EXTENSION))
}
