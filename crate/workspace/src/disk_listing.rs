use std::collections::BTreeSet;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use tree::{DraftLedger, Git, GitError, WorktreeListing, is_draft_name, plain_tree};

use crate::ListingSource;
use crate::file_failure::at;

pub const OWN_TARGET_FOLDER: &str = "target/check";

pub(crate) fn disk_listing(
	git: Option<(&Git<'static>, &ListingSource)>,
	root: &Path,
	ledger: &DraftLedger,
) -> Result<WorktreeListing, GitError> {
	let listing = match git {
		Some((repository, source)) => source.listing(repository)?,
		None => plain_listing(None, root)?,
	};
	let own_list = if git.is_some() {
		own_file_list(listing.untracked_set.iter().map(PathBuf::as_path))
	} else {
		own_file_list(listing.tree.iter().map(|(path, _)| path))
	};
	Ok(without_own_file(listing, &own_list, root, ledger))
}

fn is_built(path: &Path) -> bool {
	path.starts_with(OWN_TARGET_FOLDER)
}

fn own_file_list<'path>(path_list: impl Iterator<Item = &'path Path>) -> Vec<PathBuf> {
	path_list
		.filter(|path| {
			is_built(path)
				|| path
					.file_name()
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
	Ok(WorktreeListing::new(at(root, plain_tree)?, BTreeSet::new()))
}

fn without_own_file(
	listing: WorktreeListing,
	own_list: &[PathBuf],
	root: &Path,
	ledger: &DraftLedger,
) -> WorktreeListing {
	if own_list.is_empty() {
		return listing;
	}
	let living_set = ledger.living_set();
	let gone_set: BTreeSet<PathBuf> = own_list
		.iter()
		.filter(|path| {
			let place = root.join(path);
			is_built(path) || living_set.contains(&place) || fs::symlink_metadata(place).is_err()
		})
		.cloned()
		.collect();
	listing.without(&|path| gone_set.contains(path))
}
