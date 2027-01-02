use std::iter;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::relative_path::{climbed, resolved};

const DEPENDENCY_KEY_LIST: [&str; 5] = [
	"build-dependencies",
	"build_dependencies",
	"dependencies",
	"dev-dependencies",
	"dev_dependencies",
];
const GLOB_SIGN_LIST: [char; 3] = ['*', '?', '['];
pub(crate) const MANIFEST: &str = "Cargo.toml";
const OLD_PACKAGE_KEY: &str = "project";
const PACKAGE_KEY: &str = "package";
const PATH_KEY: &str = "path";
const WORKSPACE_KEY: &str = "workspace";

pub(crate) fn before_glob(member: &str) -> &str {
	member
		.find(GLOB_SIGN_LIST)
		.map_or(member, |at| member.get(..at).unwrap_or(member))
}

pub(crate) fn dependency_path_list(
	manifest: &Table,
	folder: &Path,
	root_manifest: Option<&Table>,
	root: &Path,
) -> Vec<PathBuf> {
	let shared = root_manifest
		.and_then(workspace)
		.and_then(|table| table.get("dependencies")?.as_table());
	let platform_list = manifest
		.get("target")
		.and_then(Value::as_table)
		.into_iter()
		.flat_map(Table::values)
		.filter_map(Value::as_table);
	iter::once(manifest)
		.chain(platform_list)
		.flat_map(|table| {
			DEPENDENCY_KEY_LIST
				.iter()
				.filter_map(|key| table.get(*key)?.as_table())
		})
		.flatten()
		.filter_map(|(name, dependency)| {
			if dependency.get(WORKSPACE_KEY).is_some() {
				let path = shared?.get(name)?.get(PATH_KEY)?.as_str()?;
				return resolved(root, Path::new(path));
			}
			resolved(folder, Path::new(dependency.get(PATH_KEY)?.as_str()?))
		})
		.collect()
}

pub(crate) fn excludes(workspace: &Table, directory: &Path, member: &Path) -> bool {
	string_list(workspace, "exclude")
		.iter()
		.filter_map(|path| resolved(directory, Path::new(path)))
		.any(|path| member.starts_with(path))
}

pub(crate) fn holds_workspace(manifest: &Table) -> bool {
	manifest.contains_key(WORKSPACE_KEY)
}

pub(crate) fn is_left_out(workspace: &Table, root: &Path, member: &Path) -> bool {
	excludes(workspace, root, member)
		&& !string_list(workspace, "members")
			.iter()
			.filter_map(|path| resolved(root, Path::new(path)))
			.any(|path| member.starts_with(path))
}

pub(crate) fn outside_list(manifest: &Table, directory: &Path) -> Vec<PathBuf> {
	let mut found = Vec::new();
	collect_path(manifest, &mut found);
	found
		.into_iter()
		.filter_map(|path| outside(directory, Path::new(path)))
		.collect()
}

pub(crate) fn outside_member_list(manifest: &Table, directory: &Path) -> Vec<PathBuf> {
	workspace(manifest)
		.map_or_default(|workspace| string_list(workspace, "members"))
		.into_iter()
		.filter_map(|member| outside(directory, Path::new(before_glob(member))))
		.collect()
}

pub(crate) fn package(manifest: &Table) -> Option<&Value> {
	manifest
		.get(PACKAGE_KEY)
		.or_else(|| manifest.get(OLD_PACKAGE_KEY))
}

pub(crate) fn parsed(text: &str) -> Option<Table> {
	text.parse().ok()
}

pub(crate) fn path_list(manifest: &Table, directory: &Path) -> Vec<PathBuf> {
	let mut found = Vec::new();
	collect_path(manifest, &mut found);
	let member_list =
		workspace(manifest).map_or_default(|workspace| string_list(workspace, "members"));
	found
		.into_iter()
		.chain(workspace_pointer(manifest))
		.chain(member_list)
		.filter_map(|path| resolved(directory, Path::new(path)))
		.collect()
}

pub(crate) fn string_list<'text>(workspace: &'text Table, key: &str) -> Vec<&'text str> {
	workspace
		.get(key)
		.and_then(Value::as_array)
		.into_iter()
		.flatten()
		.filter_map(Value::as_str)
		.collect()
}

pub(crate) fn workspace(manifest: &Table) -> Option<&Table> {
	manifest.get(WORKSPACE_KEY)?.as_table()
}

pub(crate) fn workspace_pointer(manifest: &Table) -> Option<&str> {
	package(manifest)?.get(WORKSPACE_KEY)?.as_str()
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

fn outside(directory: &Path, path: &Path) -> Option<PathBuf> {
	resolved(directory, path)
		.is_none()
		.then(|| climbed(directory, path))
}
