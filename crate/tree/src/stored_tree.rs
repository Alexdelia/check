use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::git_env::with_index;
use crate::record::{entry_of, path_of, record_list, split_once};
use crate::revision::parsed;
use crate::{Entry, Git, GitError, ObjectId, Tree};

const UNMERGED_STATUS: &[u8] = b"U";

pub(crate) fn commit_tree(git: &Git<'_>, commit: &ObjectId) -> Result<Tree, GitError> {
	let call = git.steady_call(&["ls-tree", "-r", "-z", "--full-tree", &commit.to_string()]);
	let captured = git.passed(&call)?;
	record_list(&captured.stdout)
		.map(committed_entry)
		.collect::<Option<_>>()
		.map(Tree::from_entry_list)
		.ok_or_else(|| GitError::output(&call))
}

fn committed_entry(record: &[u8]) -> Option<(PathBuf, Entry)> {
	let (header, path) = split_once(record, b'\t')?;
	let mut field_list = header.split(|byte| *byte == b' ');
	let mode = field_list.next()?;
	let id = field_list.nth(1)?;
	Some((path_of(path), entry_of(mode, id)?))
}

pub(crate) fn index_tree(git: &Git<'_>, index_file: Option<&Path>) -> Result<Tree, GitError> {
	let call = with_index(
		git.steady_call(&[
			"diff-index",
			"--cached",
			"--raw",
			"--no-abbrev",
			"--ita-invisible-in-index",
			"--ignore-submodules=none",
			"-z",
			&ObjectId::of_empty_tree(git.format()).to_string(),
		]),
		index_file,
	);
	let captured = git.passed(&call)?;
	let mut field_list = record_list(&captured.stdout);
	let mut entry_list = Vec::new();
	while let Some(header) = field_list.next() {
		let path = field_list.next().ok_or_else(|| GitError::output(&call))?;
		if header.ends_with(UNMERGED_STATUS) {
			return Err(GitError::Unmerged {
				path: path_of(path),
			});
		}
		let entry = staged_entry(header).ok_or_else(|| GitError::output(&call))?;
		entry_list.push((path_of(path), entry));
	}
	Ok(Tree::from_entry_list(entry_list))
}

pub(crate) fn private_index(
	git: &Git<'_>,
	index_file: Option<&Path>,
	directory: &Path,
) -> Result<PathBuf, GitError> {
	let source = index_file.map_or_else(
		|| git.git_dir().join("index"),
		|path| git.directory().join(path),
	);
	let copy = directory.join("index");
	match fs::copy(&source, &copy) {
		Err(error) if error.kind() != ErrorKind::NotFound => Err(GitError::file(&source, error)),
		_ => Ok(copy),
	}
}

pub(crate) fn staged_change(
	git: &Git<'_>,
	tree_id: &ObjectId,
	index_file: Option<&Path>,
) -> Result<Option<PathBuf>, GitError> {
	let call = with_index(
		git.steady_call(&[
			"diff-index",
			"--cached",
			"--name-only",
			"--no-renames",
			"--ita-invisible-in-index",
			"--ignore-submodules=none",
			"-z",
			&tree_id.to_string(),
		]),
		index_file,
	);
	let captured = git.passed(&call)?;
	Ok(record_list(&captured.stdout).next().map(path_of))
}

fn staged_entry(header: &[u8]) -> Option<Entry> {
	let mut field_list = header.split(|byte| *byte == b' ').skip(1);
	let mode = field_list.next()?;
	let id = field_list.nth(1)?;
	entry_of(mode, id)
}

pub(crate) fn write_index(git: &Git<'_>, index_file: Option<&Path>) -> Result<ObjectId, GitError> {
	let directory = TempDir::new().map_err(|error| GitError::file(git.git_dir(), error))?;
	let index = private_index(git, index_file, directory.path())?;
	let call = with_index(git.steady_call(&["write-tree"]), Some(&index));
	let captured = git.passed(&call)?;
	parsed(&call, &captured.stdout)
}
