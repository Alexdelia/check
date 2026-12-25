use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use tree::ObjectId;

use crate::BuiltSource;

const LOCK: &str = "Cargo.lock";
const MANIFEST: &str = "Cargo.toml";
const RUST_EXTENSION: &str = "rs";

type InputMap = BTreeMap<PathBuf, ObjectId>;

#[derive(Clone, Copy, Debug)]
pub(crate) struct UntoldChange<'run> {
	pub before: &'run InputMap,
	pub now: &'run InputMap,
	pub root: &'run Path,
	pub target_dir: &'run Path,
}

impl UntoldChange<'_> {
	fn changed_list(&self) -> Vec<&Path> {
		let changed = self
			.now
			.iter()
			.filter(|(path, id)| self.before.get(*path) != Some(*id));
		let deleted = self
			.before
			.iter()
			.filter(|(path, _)| !self.now.contains_key(*path));
		changed
			.chain(deleted)
			.map(|(path, _)| path.as_path())
			.filter(|path| !is_followed_by_cargo(path))
			.collect()
	}

	pub(crate) fn package_set(&self) -> io::Result<BTreeSet<PathBuf>> {
		let changed_list = self.changed_list();
		if changed_list.is_empty() {
			return Ok(BTreeSet::new());
		}
		let mut package_list: Vec<PathBuf> = self
			.now
			.keys()
			.filter(|path| path.file_name() == Some(OsStr::new(MANIFEST)))
			.filter_map(|path| path.parent())
			.map(Path::to_path_buf)
			.collect();
		package_list.sort_by_key(|package| package.components().count());
		let told_set = BuiltSource {
			base_list: &package_list,
			package_list: &package_list,
			root: self.root,
			target_dir: self.target_dir,
		}
		.read()?;
		Ok(changed_list
			.into_iter()
			.filter(|path| !told_set.contains(&self.root.join(path)))
			.filter_map(|path| holder(&package_list, path))
			.cloned()
			.collect())
	}
}

fn holder<'package>(package_list: &'package [PathBuf], path: &Path) -> Option<&'package PathBuf> {
	package_list
		.iter()
		.filter(|package| path.starts_with(package))
		.max_by_key(|package| package.components().count())
}

fn is_followed_by_cargo(path: &Path) -> bool {
	path.extension() == Some(OsStr::new(RUST_EXTENSION))
		|| path
			.file_name()
			.is_some_and(|name| name == LOCK || name == MANIFEST)
}
