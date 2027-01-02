use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::listed_source::ListedSource;
use crate::manifest::package;
use crate::relative_path::{climbed, resolved};
use crate::target_kind::KIND_LIST;

const BUILD_KEY: &str = "build";
const BUILD_SCRIPT: &str = "build.rs";
const FIRST_EDITION: &str = "2015";
const LIBRARY: &str = "src/lib.rs";
const LIBRARY_DISCOVERY: &str = "autolib";
const LIBRARY_KEY: &str = "lib";
pub(crate) const NAME_KEY: &str = "name";
pub(crate) const PATH_KEY: &str = "path";

#[derive(Clone, Copy, Debug)]
pub(crate) struct Package<'package> {
	pub edition: Option<&'package str>,
	pub folder: &'package Path,
	pub manifest: &'package Table,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Target {
	pub edition: Option<String>,
	pub path: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TargetSet {
	pub has_target: bool,
	pub is_refused: bool,
	pub target_list: Vec<Target>,
}

impl Package<'_> {
	fn build_script_list(&self, tree: &ListedSource<'_, '_>) -> Vec<&str> {
		match self.setting(BUILD_KEY) {
			Some(Value::Boolean(true)) => vec![BUILD_SCRIPT],
			Some(Value::Boolean(false)) => Vec::new(),
			Some(Value::String(path)) => vec![path],
			Some(Value::Array(path_list)) => path_list.iter().filter_map(Value::as_str).collect(),
			_ => Some(BUILD_SCRIPT)
				.filter(|path| self.reaches(path, tree))
				.into_iter()
				.collect(),
		}
	}

	pub(crate) fn discovers(&self, key: &str, has_given: bool) -> bool {
		self.setting(key)
			.and_then(Value::as_bool)
			.unwrap_or_else(|| !has_given || !self.has_first_edition())
	}

	fn found_library(&self, tree: &ListedSource<'_, '_>) -> Option<PathBuf> {
		self.path(LIBRARY).filter(|path| tree.reaches(path))
	}

	fn given_library(&self) -> Option<&Table> {
		self.manifest.get(LIBRARY_KEY)?.as_table()
	}

	pub(crate) fn has_first_edition(&self) -> bool {
		self.edition == Some(FIRST_EDITION)
	}

	pub(crate) fn has_library(&self, tree: &ListedSource<'_, '_>) -> bool {
		self.given_library().is_some()
			|| (self.discovers(LIBRARY_DISCOVERY, false) && self.found_library(tree).is_some())
	}

	pub(crate) fn name(&self) -> Option<&str> {
		self.setting(NAME_KEY)?.as_str()
	}

	fn old_library(&self, given: &Table, tree: &ListedSource<'_, '_>) -> Option<PathBuf> {
		let name = given
			.get(NAME_KEY)
			.and_then(Value::as_str)
			.map(str::to_owned)
			.or_else(|| Some(self.name()?.replace('-', "_")))?;
		self.path(&format!("src/{name}.rs"))
			.filter(|path| self.has_first_edition() && tree.reaches(path))
	}

	pub(crate) fn path(&self, path: &str) -> Option<PathBuf> {
		resolved(self.folder, Path::new(path))
	}

	fn reaches(&self, path: &str, tree: &ListedSource<'_, '_>) -> bool {
		tree.reaches(&climbed(self.folder, Path::new(path)))
	}

	fn setting(&self, key: &str) -> Option<&Value> {
		package(self.manifest)?.get(key)
	}
}

impl TargetSet {
	pub(crate) fn add(&mut self, package: &Package<'_>, given: Option<&Table>, path: PathBuf) {
		self.has_target = true;
		self.target_list.push(Target {
			edition: given
				.and_then(|table| table.get("edition")?.as_str())
				.or(package.edition)
				.map(str::to_owned),
			path,
		});
	}

	fn add_library(&mut self, package: &Package<'_>, tree: &ListedSource<'_, '_>) {
		let Some(given) = package.given_library() else {
			if package.discovers(LIBRARY_DISCOVERY, false)
				&& let Some(path) = package.found_library(tree)
			{
				self.add(package, None, path);
			}
			return;
		};
		if let Some(path) = given.get(PATH_KEY).and_then(Value::as_str) {
			self.add_named(package, Some(given), path, tree);
			return;
		}
		match package
			.found_library(tree)
			.or_else(|| package.old_library(given, tree))
		{
			Some(path) => self.add(package, Some(given), path),
			None => self.is_refused = true,
		}
	}

	pub(crate) fn add_named(
		&mut self,
		package: &Package<'_>,
		given: Option<&Table>,
		path: &str,
		tree: &ListedSource<'_, '_>,
	) {
		match package.path(path).filter(|place| tree.reaches(place)) {
			Some(place) => self.add(package, given, place),
			None if package.reaches(path, tree) => self.has_target = true,
			None => self.is_refused = true,
		}
	}
}

pub(crate) fn target_set(package: &Package<'_>, tree: &ListedSource<'_, '_>) -> TargetSet {
	let mut found = TargetSet::default();
	found.add_library(package, tree);
	for kind in KIND_LIST {
		kind.add_target(package, tree, &mut found);
	}
	found.is_refused |= !found.has_target;
	for path in package.build_script_list(tree) {
		found.add_named(package, None, path, tree);
	}
	found
}
