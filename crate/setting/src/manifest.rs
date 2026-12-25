use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::relative_path::{climbed, resolved};

pub(crate) const MANIFEST: &str = "Cargo.toml";
const PATH_KEY: &str = "path";
const WORKSPACE_KEY: &str = "workspace";

pub(crate) fn excludes(workspace: &Table, directory: &Path, member: &Path) -> bool {
	string_list(workspace, "exclude")
		.iter()
		.filter_map(|path| resolved(directory, Path::new(path)))
		.any(|path| member.starts_with(path))
}

pub(crate) fn holds_workspace(manifest: &Table) -> bool {
	manifest.contains_key(WORKSPACE_KEY)
}

pub(crate) fn outside_list(manifest: &Table, directory: &Path) -> Vec<PathBuf> {
	let mut found = Vec::new();
	collect_path(manifest, &mut found);
	found
		.into_iter()
		.map(Path::new)
		.filter(|path| resolved(directory, path).is_none())
		.map(|path| climbed(directory, path))
		.collect()
}

pub(crate) fn parsed(text: &str) -> Option<Table> {
	text.parse().ok()
}

pub(crate) fn path_list(manifest: &Table, directory: &Path) -> Vec<PathBuf> {
	let mut found = Vec::new();
	collect_path(manifest, &mut found);
	let workspace_path = manifest
		.get("package")
		.and_then(|package| package.get(WORKSPACE_KEY))
		.and_then(Value::as_str);
	let member_list =
		workspace(manifest).map_or_default(|workspace| string_list(workspace, "members"));
	found
		.into_iter()
		.chain(workspace_path)
		.chain(member_list)
		.filter_map(|path| resolved(directory, Path::new(path)))
		.collect()
}

pub(crate) fn workspace(manifest: &Table) -> Option<&Table> {
	manifest.get(WORKSPACE_KEY)?.as_table()
}

fn collect_path<'text>(table: &'text Table, found: &mut Vec<&'text str>) {
	for (key, value) in table {
		match value {
			Value::Array(list) => {
				for inner in list.iter().filter_map(Value::as_table) {
					collect_path(inner, found);
				}
			}
			Value::String(path) if key == PATH_KEY => found.push(path),
			Value::Table(inner) => collect_path(inner, found),
			Value::Boolean(_)
			| Value::Datetime(_)
			| Value::Float(_)
			| Value::Integer(_)
			| Value::String(_) => {}
		}
	}
}

fn string_list<'text>(workspace: &'text Table, key: &str) -> Vec<&'text str> {
	workspace
		.get(key)
		.and_then(Value::as_array)
		.into_iter()
		.flatten()
		.filter_map(Value::as_str)
		.collect()
}
