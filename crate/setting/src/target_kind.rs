use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use source::SourceTree as _;
use toml::{Table, Value};

use crate::listed_source::ListedSource;
use crate::package_target::{NAME_KEY, PATH_KEY, Package, TargetSet};

pub(crate) const KIND_LIST: [TargetKind; 4] = [
	TargetKind {
		discovery_key: "autobenches",
		folder: "benches",
		key: BENCH,
	},
	TargetKind {
		discovery_key: "autobins",
		folder: "src/bin",
		key: BINARY,
	},
	TargetKind {
		discovery_key: "autoexamples",
		folder: "examples",
		key: "example",
	},
	TargetKind {
		discovery_key: "autotests",
		folder: "tests",
		key: "test",
	},
];
const BENCH: &str = "bench";
const BINARY: &str = "bin";
const MAIN: &str = "main.rs";
const OLD_BENCH: &str = "src/bench.rs";
const OLD_BINARY: &str = "src/bin/main.rs";
const PROGRAM: &str = "src/main.rs";
const RUST_EXTENSION: &str = "rs";

#[derive(Clone, Copy, Debug)]
pub(crate) struct TargetKind {
	discovery_key: &'static str,
	folder: &'static str,
	key: &'static str,
}

type FoundMap = BTreeMap<String, Vec<PathBuf>>;

impl TargetKind {
	pub(crate) fn add_target(
		self,
		package: &Package<'_>,
		tree: &ListedSource<'_, '_>,
		found: &mut TargetSet,
	) {
		let given_list: Vec<&Table> = package
			.manifest
			.get(self.key)
			.and_then(Value::as_array)
			.into_iter()
			.flatten()
			.filter_map(Value::as_table)
			.collect();
		let mut found_map = self.found_map(package, tree);
		let mut taken_set = BTreeSet::new();
		for &given in &given_list {
			match given.get(PATH_KEY).and_then(Value::as_str) {
				Some(path) => {
					taken_set.extend(package.path(path));
					found.add_named(package, Some(given), path, tree);
				}
				None => match self.given_path(given, package, &found_map, tree) {
					Some(path) => found.add(package, Some(given), path),
					None => found.is_refused |= self.key == BINARY,
				},
			}
		}
		for given in &given_list {
			if let Some(name) = given.get(NAME_KEY).and_then(Value::as_str) {
				drop(found_map.remove(name));
			}
		}
		if package.discovers(self.discovery_key, !given_list.is_empty()) {
			for path in found_map
				.into_values()
				.flatten()
				.filter(|path| !taken_set.contains(path))
			{
				found.add(package, None, path);
			}
		}
	}

	fn found_map(self, package: &Package<'_>, tree: &ListedSource<'_, '_>) -> FoundMap {
		let mut found_map = FoundMap::new();
		if self.key == BINARY
			&& let (Some(name), Some(path)) = (package.name(), package.path(PROGRAM))
			&& tree.reaches(&path)
		{
			found_map.entry(name.to_owned()).or_default().push(path);
		}
		let Some(folder) = package.path(self.folder) else {
			return found_map;
		};
		for inside in inside_set(&folder, tree) {
			if let Some(name) = target_name(&inside) {
				found_map
					.entry(name)
					.or_default()
					.push(folder.join(&inside));
			}
		}
		found_map
	}

	fn given_path(
		self,
		given: &Table,
		package: &Package<'_>,
		found_map: &FoundMap,
		tree: &ListedSource<'_, '_>,
	) -> Option<PathBuf> {
		let name = given.get(NAME_KEY)?.as_str()?;
		if let Some([only]) = found_map.get(name).map(Vec::as_slice) {
			return Some(only.clone());
		}
		self.old_path_list(name, package, tree)
			.into_iter()
			.filter_map(|path| package.path(&path))
			.find(|path| tree.reaches(path))
	}

	fn old_path_list(
		self,
		name: &str,
		package: &Package<'_>,
		tree: &ListedSource<'_, '_>,
	) -> Vec<String> {
		if !package.has_first_edition() {
			return Vec::new();
		}
		match self.key {
			BENCH if name == BENCH => vec![OLD_BENCH.to_owned()],
			BINARY => (!package.has_library(tree))
				.then(|| format!("src/{name}.{RUST_EXTENSION}"))
				.into_iter()
				.chain([PROGRAM, OLD_BINARY].map(str::to_owned))
				.collect(),
			_ => Vec::new(),
		}
	}
}

fn inside_set(folder: &Path, tree: &ListedSource<'_, '_>) -> BTreeSet<PathBuf> {
	let real = tree.real_path(folder);
	let listed_iterator = tree
		.below(&real)
		.filter_map(|path| path.strip_prefix(&real).ok())
		.filter(|inside| target_name(inside).is_some())
		.map(Path::to_path_buf);
	let disk_iterator = tree
		.disk_name_list(&real)
		.into_iter()
		.map(PathBuf::from)
		.flat_map(|name| [name.join(MAIN), name])
		.filter(|inside| target_name(inside).is_some() && tree.reaches(&real.join(inside)));
	listed_iterator.chain(disk_iterator).collect()
}

fn target_name(inside: &Path) -> Option<String> {
	let mut part_iterator = inside.components().map(Component::as_os_str);
	let first = Path::new(part_iterator.next()?);
	let name = match (part_iterator.next(), part_iterator.next()) {
		(None, _) if first.extension() == Some(OsStr::new(RUST_EXTENSION)) => first.file_stem()?,
		(Some(file), None) if file == MAIN => first.as_os_str(),
		_ => return None,
	};
	name.to_str()
		.filter(|text| !text.starts_with('.'))
		.map(str::to_owned)
}
