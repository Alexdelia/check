use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Component, Path, PathBuf};

use crate::record::{path_of, record_list, split_once};
use crate::stored_tree::commit_tree;
use crate::{Entry, EntryKind, Git, ObjectId, Tree};

const DECLARATION_FILE: &str = ".gitmodules";
const LINK_PREFIX: &[u8] = b"gitdir: ";
const NAME_PREFIX: &[u8] = b"submodule.";
const NAME_SUFFIX: &[u8] = b".path";
const PATH_PATTERN: &str = r"^submodule\..*\.path$";
const REPOSITORY_NAME: &str = ".git";
const STORE_FOLDER: &str = "modules";

#[derive(Debug)]
pub(crate) struct SubmoduleSource<'source, 'capture> {
	git: &'source Git<'capture>,
	name_map: BTreeMap<PathBuf, PathBuf>,
}

impl<'source, 'capture> SubmoduleSource<'source, 'capture> {
	pub(crate) fn find(&self, path: &Path, commit: &ObjectId) -> Option<(Git<'capture>, Tree)> {
		let place = self.git.root().map(|root| root.join(path));
		let stored_name = self.name_map.get(path).map_or(path, PathBuf::as_path);
		let stored = [self.git.git_dir(), self.git.common_dir()]
			.into_iter()
			.filter(|_| is_plain(stored_name))
			.map(|folder| folder.join(STORE_FOLDER).join(stored_name));
		place
			.as_deref()
			.and_then(own_repository)
			.into_iter()
			.chain(stored)
			.filter(|directory| directory.is_dir())
			.find_map(|directory| {
				let root = place
					.clone()
					.filter(|folder| folder.is_dir())
					.unwrap_or_else(|| directory.clone());
				let git = Git::new(
					self.git.capture(),
					self.git.format(),
					directory.clone(),
					directory,
					Some(root),
				);
				let tree = commit_tree(&git, commit).ok()?;
				Some((git, tree))
			})
	}

	pub(crate) fn new(git: &'source Git<'capture>, tree: &Tree) -> Self {
		let name_map = tree
			.get(Path::new(DECLARATION_FILE))
			.and_then(|entry| name_map(git, entry))
			.unwrap_or_default();
		Self { git, name_map }
	}
}

fn is_plain(name: &Path) -> bool {
	name.components()
		.all(|component| matches!(component, Component::Normal(_)))
}

fn name_map(git: &Git<'_>, declaration: &Entry) -> Option<BTreeMap<PathBuf, PathBuf>> {
	let call = git.steady_call(&[
		"config",
		"--blob",
		&declaration.id.to_string(),
		"--null",
		"--get-regexp",
		PATH_PATTERN,
	]);
	let captured = git.passed(&call).ok()?;
	Some(
		record_list(&captured.stdout)
			.filter_map(|record| {
				let (key, path) = split_once(record, b'\n')?;
				let name = key.strip_prefix(NAME_PREFIX)?.strip_suffix(NAME_SUFFIX)?;
				Some((path_of(path), path_of(name)))
			})
			.collect(),
	)
}

fn own_repository(place: &Path) -> Option<PathBuf> {
	let own = place.join(REPOSITORY_NAME);
	if own.is_dir() {
		return Some(own);
	}
	let text = fs::read(own).ok()?;
	let target = text.strip_prefix(LINK_PREFIX)?.trim_ascii_end();
	Some(place.join(OsStr::from_bytes(target)))
}

pub(crate) fn submodule_list(tree: &Tree) -> Vec<(PathBuf, ObjectId)> {
	tree.iter()
		.filter(|located| located.1.kind == EntryKind::Submodule)
		.map(|(path, entry)| (path.to_path_buf(), entry.id))
		.collect()
}
