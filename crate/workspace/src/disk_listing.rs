use std::collections::BTreeSet;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use tree::{DraftLedger, Git, GitError, Tree, WorktreeListing, is_draft_name, plain_tree};

use crate::file_failure::at;

pub(crate) fn disk_listing(
	git: Option<&Git<'static>>,
	root: &Path,
	ledger: &DraftLedger,
) -> Result<WorktreeListing, GitError> {
	let listing = plain_listing(git, root)?;
	let named_list = if git.is_some() {
		draft_named(listing.untracked_set.iter().map(PathBuf::as_path))
	} else {
		draft_named(listing.tree.iter().map(|(path, _)| path))
	};
	Ok(without_draft(listing, &named_list, root, ledger))
}

fn draft_named<'path>(path_list: impl Iterator<Item = &'path Path>) -> Vec<PathBuf> {
	path_list
		.filter(|path| {
			path.file_name()
				.is_some_and(|name| is_draft_name(name.as_bytes()))
		})
		.map(Path::to_path_buf)
		.collect()
}

pub(crate) fn plain_listing(
	git: Option<&Git<'static>>,
	root: &Path,
) -> Result<WorktreeListing, GitError> {
	if let Some(repository) = git {
		return repository.worktree_tree();
	}
	Ok(WorktreeListing {
		tree: at(root, plain_tree)?,
		untracked_set: BTreeSet::new(),
	})
}

fn without_draft(
	listing: WorktreeListing,
	named_list: &[PathBuf],
	root: &Path,
	ledger: &DraftLedger,
) -> WorktreeListing {
	if named_list.is_empty() {
		return listing;
	}
	let living_set = ledger.living_set();
	let gone_set: BTreeSet<&Path> = named_list
		.iter()
		.filter(|path| {
			let place = root.join(path);
			living_set.contains(&place) || fs::symlink_metadata(place).is_err()
		})
		.map(PathBuf::as_path)
		.collect();
	let entry_list = listing
		.tree
		.iter()
		.filter(|(path, _)| !gone_set.contains(path))
		.map(|(path, entry)| (path.to_path_buf(), *entry))
		.collect();
	WorktreeListing {
		tree: Tree::from_entry_list(entry_list),
		untracked_set: listing
			.untracked_set
			.iter()
			.filter(|path| !gone_set.contains(path.as_path()))
			.cloned()
			.collect(),
	}
}
