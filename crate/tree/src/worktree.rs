use std::collections::{BTreeSet, HashMap};
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::change_time::ChangeTime;
use crate::disk::{self, OnDisk};
use crate::git_listing::{Listing, Status};
use crate::listed_file::ListedFile;
use crate::local_file_system::{DeviceMap, IsLocal};
use crate::record::path_of;
use crate::sight::Sight;
use crate::submodule::submodule_id;
use crate::tracked_file::TrackedFile;
use crate::{Entry, EntryKind, Git, GitError, ObjectId, WorktreeListing, parallel};

#[derive(Clone, Copy)]
pub(crate) struct Observer<'probe> {
	pub begun: SystemTime,
	pub is_local: IsLocal<'probe>,
}

fn doubtful_set<'output>(
	seen_list: &[Option<Metadata>],
	tracked_list: &[TrackedFile<'output>],
	status_list: &[Status<'output>],
) -> BTreeSet<&'output [u8]> {
	let changed = status_list.iter().filter_map(|status| match *status {
		Status::Doubtful(path) | Status::Untracked(path) => Some(path),
		Status::Ignored(_) | Status::Nested | Status::Settled => None,
	});
	let touched = tracked_list
		.iter()
		.zip(seen_list)
		.filter(|judged| !is_untouched(judged.0, judged.1.as_ref()))
		.map(|judged| judged.0.path());
	changed.chain(touched).collect()
}

fn entry_on_disk(
	git: &Git<'_>,
	root: &Path,
	path: &Path,
	tracked: Option<&Entry>,
) -> Result<Option<Entry>, GitError> {
	let found = disk::read(root, path).map_err(|source| GitError::file(path, source))?;
	let submodule = tracked.filter(|entry| entry.kind == EntryKind::Submodule);
	match (found, submodule) {
		(OnDisk::Content(byte_list, kind), _) => Ok(Some(Entry {
			id: ObjectId::of_blob(git.format(), &byte_list),
			kind: git.kind_by_mode(kind, tracked.map(|entry| entry.kind)),
		})),
		(OnDisk::Directory, Some(recorded)) => {
			submodule_id(git.capture(), &root.join(path), recorded.id).map(|id| {
				Some(Entry {
					id,
					kind: EntryKind::Submodule,
				})
			})
		}
		(OnDisk::Absent | OnDisk::Directory, _) => Ok(None),
	}
}

fn is_untouched(file: &TrackedFile<'_>, seen: Option<&Metadata>) -> bool {
	file.is_trusted() && seen.map(ChangeTime::of) == Some(file.change_time())
}

fn untracked_set(status_list: &[Status<'_>], file_list: &[ListedFile]) -> BTreeSet<PathBuf> {
	let listed_set: BTreeSet<&Path> = file_list.iter().map(|file| file.path.as_path()).collect();
	status_list
		.iter()
		.filter_map(|status| match *status {
			Status::Untracked(path) => Some(path_of(path)),
			Status::Doubtful(_) | Status::Ignored(_) | Status::Nested | Status::Settled => None,
		})
		.filter(|path| listed_set.contains(path.as_path()))
		.collect()
}

pub(crate) fn disk_file(
	git: &Git<'_>,
	root: &Path,
	path: PathBuf,
	tracked: Option<&Entry>,
) -> Result<Option<ListedFile>, GitError> {
	let sight = fs::symlink_metadata(root.join(&path))
		.ok()
		.map(|metadata| Sight::of(&metadata));
	let found = entry_on_disk(git, root, &path, tracked)?;
	Ok(found.map(|entry| ListedFile {
		entry,
		path,
		sight: sight.filter(|_| entry.kind != EntryKind::Submodule),
	}))
}

pub(crate) fn listed_tree(
	git: &Git<'_>,
	snapshot_index: Option<&Path>,
	observer: Option<Observer<'_>>,
) -> Result<WorktreeListing, GitError> {
	let root = git.root().ok_or_else(|| GitError::WithoutWorktree {
		git_dir: git.git_dir().to_path_buf(),
	})?;
	let listing = Listing::of(git, snapshot_index)?;
	let tracked_list = listing.tracked_list()?;
	let status_list = listing.status_list()?;
	let seen_list = parallel::map(&tracked_list, |file| {
		fs::symlink_metadata(root.join(path_of(file.path()))).ok()
	});
	let doubtful_set = doubtful_set(&seen_list, &tracked_list, &status_list);
	let tracked_map: HashMap<&[u8], Entry> = tracked_list
		.iter()
		.map(|file| (file.path(), file.entry()))
		.collect();
	let mut file_list: Vec<ListedFile> = tracked_list
		.iter()
		.zip(&seen_list)
		.filter(|(file, _)| !doubtful_set.contains(file.path()))
		.map(|(file, seen)| ListedFile {
			entry: file.entry(),
			path: path_of(file.path()),
			sight: seen.as_ref().map(Sight::of),
		})
		.collect();
	let doubtful_list: Vec<&[u8]> = doubtful_set.into_iter().collect();
	for found in parallel::map(&doubtful_list, |name| {
		disk_file(git, root, path_of(name), tracked_map.get(name))
	}) {
		file_list.extend(found?);
	}
	let begun = observer.map_or(SystemTime::UNIX_EPOCH, |watching| watching.begun);
	let mut device_map = DeviceMap::default();
	if let Some(watching) = observer {
		device_map.learn(root, &file_list, watching.is_local);
	}
	let untracked_set = untracked_set(&status_list, &file_list);
	Ok(WorktreeListing::of(
		file_list,
		untracked_set,
		begun,
		&device_map,
	))
}
