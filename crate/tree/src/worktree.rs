use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::disk::{self, OnDisk};
use crate::record::path_of;
use crate::submodule::submodule_id;
use crate::worktree_listing::{Listing, Status, Tracked};
use crate::{Entry, EntryKind, Git, GitError, ObjectId, Tree, parallel};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WorktreeListing {
	pub tree: Tree,
	pub untracked_set: BTreeSet<PathBuf>,
}

fn doubtful_set<'output>(
	tracked_list: &[Tracked<'output>],
	status_list: &[Status<'output>],
) -> BTreeSet<&'output [u8]> {
	let changed = status_list.iter().filter_map(|status| match *status {
		Status::Doubtful(path) | Status::Untracked(path) => Some(path),
		Status::Settled => None,
	});
	let untrusted = tracked_list
		.iter()
		.filter(|file| !file.is_trusted())
		.map(Tracked::path);
	changed.chain(untrusted).collect()
}

fn entry_on_disk(
	git: &Git<'_>,
	root: &Path,
	path: &Path,
	submodule: Option<&ObjectId>,
) -> Result<Option<Entry>, GitError> {
	let found = disk::read(root, path).map_err(|source| GitError::file(path, source))?;
	match (found, submodule) {
		(OnDisk::Content(byte_list, kind), _) => Ok(Some(Entry {
			id: ObjectId::of_blob(git.format(), &byte_list),
			kind,
		})),
		(OnDisk::Directory, Some(recorded)) => {
			submodule_id(git.capture(), &root.join(path), *recorded).map(|id| {
				Some(Entry {
					id,
					kind: EntryKind::Submodule,
				})
			})
		}
		(OnDisk::Absent | OnDisk::Directory, _) => Ok(None),
	}
}

pub(crate) fn worktree_tree(git: &Git<'_>) -> Result<WorktreeListing, GitError> {
	let root = git.root().ok_or_else(|| GitError::WithoutWorktree {
		git_dir: git.git_dir().to_path_buf(),
	})?;
	let listing = Listing::of(git)?;
	let tracked_list = listing.tracked_list()?;
	let status_list = listing.status_list()?;
	let doubtful_set = doubtful_set(&tracked_list, &status_list);
	let submodule_map: HashMap<&[u8], ObjectId> = tracked_list
		.iter()
		.filter(|file| file.entry().kind == EntryKind::Submodule)
		.map(|file| (file.path(), file.entry().id))
		.collect();
	let mut entry_list: Vec<(PathBuf, Entry)> = tracked_list
		.iter()
		.filter(|file| !doubtful_set.contains(file.path()))
		.map(|file| (path_of(file.path()), file.entry()))
		.collect();
	let doubtful_list: Vec<&[u8]> = doubtful_set.into_iter().collect();
	for found in parallel::map(&doubtful_list, |name| {
		let path = path_of(name);
		entry_on_disk(git, root, &path, submodule_map.get(name))
			.map(|entry| entry.map(|present| (path, present)))
	}) {
		entry_list.extend(found?);
	}
	let tree = Tree::from_entry_list(entry_list);
	let untracked_set = status_list
		.iter()
		.filter_map(|status| match *status {
			Status::Untracked(path) => Some(path_of(path)),
			Status::Doubtful(_) | Status::Settled => None,
		})
		.filter(|path| tree.contains(path))
		.collect();
	Ok(WorktreeListing {
		tree,
		untracked_set,
	})
}
