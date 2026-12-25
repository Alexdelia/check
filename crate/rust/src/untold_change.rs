use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use tree::ObjectId;

use crate::BuiltSource;
use crate::included_file::IncludedFile;
use crate::script_run::is_followed_by_cargo;

const MANIFEST: &str = "Cargo.toml";

type InputMap = BTreeMap<PathBuf, ObjectId>;

#[derive(Clone, Copy, Debug)]
pub(crate) struct UntoldChange<'run> {
	pub before: &'run InputMap,
	pub is_documentation: bool,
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
			.collect()
	}

	fn including_list<'package>(
		&self,
		package_list: &'package [PathBuf],
		changed_list: &[&Path],
	) -> Vec<&'package PathBuf> {
		package_list
			.iter()
			.filter(|package| {
				let source_list = self
					.now
					.keys()
					.filter(|path| holder(package_list, path) == Some(*package));
				let included = IncludedFile::of_documentation(self.root, source_list);
				changed_list.iter().any(|path| {
					holder(package_list, path) != Some(*package)
						&& (included.is_hidden || included.path_set.contains(&self.root.join(path)))
				})
			})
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
		let built = BuiltSource {
			base_list: &package_list,
			package_list: &package_list,
			root: self.root,
			target_dir: self.target_dir,
			unit_set: None,
		};
		let told_set = built.read()?;
		let mut stale_set: BTreeSet<PathBuf> = changed_list
			.iter()
			.filter(|path| !is_followed_by_cargo(path))
			.filter(|path| !told_set.contains(&self.root.join(path)))
			.filter_map(|path| holder(&package_list, path))
			.cloned()
			.collect();
		for run in built.script_run_list()? {
			if let Ok(package) = run.package.strip_prefix(self.root)
				&& changed_list
					.iter()
					.any(|path| run.may_read(&self.root.join(path)))
			{
				let _: bool = stale_set.insert(package.to_path_buf());
			}
		}
		if self.is_documentation {
			stale_set.extend(
				self.including_list(&package_list, &changed_list)
					.into_iter()
					.cloned(),
			);
		}
		Ok(stale_set)
	}
}

fn holder<'package>(package_list: &'package [PathBuf], path: &Path) -> Option<&'package PathBuf> {
	package_list
		.iter()
		.filter(|package| path.starts_with(package))
		.max_by_key(|package| package.components().count())
}
