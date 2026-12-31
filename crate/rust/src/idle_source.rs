use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::mem::take;
use std::path::{Component, Path, PathBuf};

use source::{Code, Inclusion, Module};

use crate::compiled_source::normal;

const BUILD_CONDITION_LIST: [&str; 13] = [
	"all",
	"any",
	"cfg",
	"cfg_attr",
	"debug_assertions",
	"doc",
	"doctest",
	"false",
	"feature",
	"not",
	"proc_macro",
	"test",
	"true",
];
const MAIN: &str = "main.rs";
const ROOT_LIST: [&str; 3] = ["lib", "main", "mod"];
const RUST_EXTENSION: &str = "rs";
const SOURCE_FOLDER: &str = "src";
const TEST_FOLDER: &str = "tests";

#[derive(Clone, Copy, Debug)]
pub struct BuiltTree<'run> {
	pub built_set: &'run BTreeSet<PathBuf>,
	pub input_set: &'run BTreeSet<PathBuf>,
	pub package_list: &'run [PathBuf],
	pub root: &'run Path,
}

#[derive(Debug)]
struct Declaration {
	file: PathBuf,
	is_unsure: bool,
}

#[derive(Debug, Default)]
struct SourceMap {
	declared_map: BTreeMap<PathBuf, Vec<Declaration>>,
	included_set: BTreeSet<PathBuf>,
	is_named_by_macro: bool,
	possible_list: Vec<(PathBuf, Vec<Module>)>,
}

impl BuiltTree<'_> {
	#[must_use]
	pub fn idle_set(&self) -> BTreeSet<PathBuf> {
		let mut idle_set: BTreeSet<PathBuf> = self
			.input_set
			.iter()
			.filter(|path| is_rust(path) && !self.built_set.contains(*path) && self.is_owned(path))
			.cloned()
			.collect();
		if !idle_set.is_empty() {
			let source_map = SourceMap::read(self.root, self.input_set);
			idle_set.retain(|path| !source_map.explains(path));
		}
		idle_set
	}

	fn is_built_below(&self, folder: &Path) -> bool {
		self.built_set
			.range(folder.to_path_buf()..)
			.next()
			.is_some_and(|path| path.starts_with(folder))
	}

	fn is_owned(&self, path: &Path) -> bool {
		let Some(package) = path
			.ancestors()
			.skip(1)
			.find(|folder| self.package_list.iter().any(|known| known == folder))
		else {
			return false;
		};
		let Ok(inside) = path.strip_prefix(package) else {
			return false;
		};
		let part_list: Vec<&OsStr> = inside.components().map(Component::as_os_str).collect();
		match part_list.as_slice() {
			[first, _, ..] if *first == SOURCE_FOLDER => {
				self.is_built_below(&package.join(SOURCE_FOLDER))
			}
			[first, _] if *first == TEST_FOLDER => self.is_built_below(&package.join(TEST_FOLDER)),
			[first, folder, _, ..] if *first == TEST_FOLDER => self
				.built_set
				.contains(&package.join(TEST_FOLDER).join(folder).join(MAIN)),
			_ => false,
		}
	}
}

impl SourceMap {
	fn add(&mut self, file: &Path, text: &str) {
		let code = Code::of(text);
		let search = code.module_search();
		let module_list = &search.declared_list;
		for module in module_list {
			let is_unsure = module.is_in_macro
				|| module
					.condition_list
					.iter()
					.any(|word| !BUILD_CONDITION_LIST.contains(&word.as_str()));
			self.declare(file, module, is_unsure);
		}
		self.is_named_by_macro |= search.named_by_macro;
		self.possible_list
			.push((file.to_path_buf(), search.possible_list));
		let is_module = |path: &String| {
			module_list
				.iter()
				.any(|module| module.path_list.contains(path))
		};
		let folder = file.parent().unwrap_or_else(|| Path::new(""));
		self.included_set.extend(
			code.inclusion_list()
				.iter()
				.filter(|inclusion| !inclusion.is_from_package)
				.map(Inclusion::path)
				.filter(|path| !is_module(path))
				.map(|path| normal(&folder.join(path))),
		);
	}

	fn declare(&mut self, file: &Path, module: &Module, is_unsure: bool) {
		for place in place_list(file, module) {
			self.declared_map
				.entry(place)
				.or_default()
				.push(Declaration {
					file: file.to_path_buf(),
					is_unsure,
				});
		}
	}

	fn explains(&self, path: &Path) -> bool {
		let mut seen_set = BTreeSet::new();
		let mut waiting_list = vec![path];
		while let Some(file) = waiting_list.pop() {
			if !seen_set.insert(file) {
				continue;
			}
			if self.included_set.contains(file) {
				return true;
			}
			for declaration in self.declared_map.get(file).into_iter().flatten() {
				if declaration.is_unsure {
					return true;
				}
				waiting_list.push(&declaration.file);
			}
		}
		false
	}

	fn read(root: &Path, input_set: &BTreeSet<PathBuf>) -> Self {
		let mut source_map = Self::default();
		for file in input_set.iter().filter(|path| is_rust(path)) {
			if let Ok(content) = fs::read(root.join(file)) {
				source_map.add(file, &String::from_utf8_lossy(&content));
			}
		}
		if source_map.is_named_by_macro {
			for (file, module_list) in take(&mut source_map.possible_list) {
				for module in &module_list {
					source_map.declare(&file, module, true);
				}
			}
		}
		source_map
	}
}

fn is_rust(path: &Path) -> bool {
	path.extension() == Some(OsStr::new(RUST_EXTENSION))
}

fn module_folder_list(file: &Path) -> Vec<PathBuf> {
	let folder = file.parent().unwrap_or_else(|| Path::new(""));
	let stem = file.file_stem().unwrap_or_default();
	if ROOT_LIST.iter().any(|root| stem == *root) {
		return vec![folder.to_path_buf()];
	}
	vec![folder.join(stem), folder.to_path_buf()]
}

fn place_list(file: &Path, module: &Module) -> Vec<PathBuf> {
	let folder_list = module_folder_list(file);
	if !module.path_list.is_empty() {
		return module
			.path_list
			.iter()
			.flat_map(|path| {
				folder_list
					.iter()
					.chain(file.parent().map(Path::to_path_buf).as_ref())
					.map(|folder| normal(&folder.join(path)))
					.collect::<Vec<_>>()
			})
			.collect();
	}
	folder_list
		.iter()
		.flat_map(|folder| {
			let place = module
				.name_list
				.iter()
				.fold(folder.clone(), |place, name| place.join(name));
			[place.with_extension(RUST_EXTENSION), place.join("mod.rs")]
		})
		.collect()
}
