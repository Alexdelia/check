use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use toml::{Table, Value};

const DEPENDENCY_LIST: [&str; 3] = ["build-dependencies", "dependencies", "dev-dependencies"];
const MANIFEST: &str = "Cargo.toml";
const PACKAGE_LIST: [&str; 2] = ["package", "project"];
const PATH: &str = "path";
const REPLACED_LIST: [&str; 2] = ["patch", "replace"];
const TARGET: &str = "target";
const WORKSPACE: &str = "workspace";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PackageGraph(BTreeMap<PathBuf, BTreeSet<PathBuf>>);

type ManifestMap = BTreeMap<PathBuf, Table>;

impl PackageGraph {
	#[must_use]
	pub fn owner(&self, file: &Path) -> Option<&Path> {
		file.ancestors()
			.skip(1)
			.find_map(|folder| self.0.get_key_value(folder))
			.map(|(directory, _)| directory.as_path())
	}

	#[must_use]
	pub fn reached_set(&self, from: &Path) -> BTreeSet<&Path> {
		let mut reached_set = BTreeSet::new();
		let mut waiting_list = vec![from];
		while let Some(directory) = waiting_list.pop() {
			if let Some((known, needed_set)) = self.0.get_key_value(directory)
				&& reached_set.insert(known.as_path())
			{
				waiting_list.extend(needed_set.iter().map(PathBuf::as_path));
			}
		}
		reached_set
	}

	pub fn read<'path, PathList>(
		path_list: PathList,
		text_of: &dyn Fn(&Path) -> Option<String>,
	) -> Option<Self>
	where
		PathList: Iterator<Item = &'path Path>,
	{
		let manifest_map: ManifestMap = path_list
			.filter(|path| path.file_name().is_some_and(|name| name == MANIFEST))
			.map(|path| {
				let directory = path.parent().unwrap_or_else(|| Path::new(""));
				Some((directory.to_path_buf(), text_of(path)?.parse().ok()?))
			})
			.collect::<Option<_>>()?;
		manifest_map
			.iter()
			.filter(|(_, manifest)| PACKAGE_LIST.iter().any(|name| manifest.contains_key(*name)))
			.map(|(directory, manifest)| {
				let needed_set = needed_set(directory, manifest, &manifest_map)?;
				Some((directory.clone(), needed_set))
			})
			.collect::<Option<_>>()
			.map(Self)
	}
}

fn dependency_table_list(manifest: &Table) -> Vec<&Table> {
	let own = DEPENDENCY_LIST
		.iter()
		.filter_map(|name| manifest.get(*name)?.as_table());
	let of_target = manifest
		.get(TARGET)
		.and_then(Value::as_table)
		.into_iter()
		.flat_map(Table::values)
		.filter_map(Value::as_table)
		.flat_map(dependency_table_list);
	own.chain(of_target).collect()
}

fn inherited(directory: &Path, name: &str, manifest_map: &ManifestMap) -> Option<Vec<PathBuf>> {
	let (root, shared) = directory.ancestors().find_map(|folder| {
		let table = manifest_map.get(folder)?.get(WORKSPACE)?.as_table()?;
		Some((folder, table))
	})?;
	let told = shared.get("dependencies")?.get(name)?;
	Some(named_path(root, told).into_iter().collect())
}

fn named_path(directory: &Path, dependency: &Value) -> Option<PathBuf> {
	let mut named = PathBuf::new();
	for part in directory.join(dependency.get(PATH)?.as_str()?).components() {
		match part {
			Component::CurDir => {}
			Component::ParentDir if named.pop() => {}
			Component::Normal(_)
			| Component::ParentDir
			| Component::Prefix(_)
			| Component::RootDir => named.push(part),
		}
	}
	Some(named)
}

fn needed_set(
	directory: &Path,
	manifest: &Table,
	manifest_map: &ManifestMap,
) -> Option<BTreeSet<PathBuf>> {
	if REPLACED_LIST
		.iter()
		.any(|name| manifest.contains_key(*name))
	{
		return None;
	}
	let mut needed_set = BTreeSet::new();
	for (name, told) in dependency_table_list(manifest).into_iter().flatten() {
		if told.get(WORKSPACE).and_then(Value::as_bool) == Some(true) {
			needed_set.extend(inherited(directory, name, manifest_map)?);
		} else {
			needed_set.extend(named_path(directory, told));
		}
	}
	Some(needed_set)
}
