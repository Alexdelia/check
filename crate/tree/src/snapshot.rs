use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf, absolute};

use lockfile::LockFile;

use crate::snapshot_filling::{Filling, kept_index};
use crate::snapshot_store::SnapshotStore;
use crate::{Git, GitError, ObjectId, Tree, WorktreeListing, placement, worktree};

#[derive(Debug)]
pub struct Snapshot {
	_lock: LockFile,
	commit: Option<ObjectId>,
	directory: PathBuf,
	link_map: BTreeMap<PathBuf, PathBuf>,
	root: PathBuf,
	tracked: Tree,
	tree: ObjectId,
}

impl Snapshot {
	pub fn fill(&self, git: &Git<'_>) -> Result<(), GitError> {
		let filling = GitError::at(&self.directory, |path| Filling::start(path, &self.root))?;
		SnapshotStore::new(git, self.root.clone(), filling.index(), self.commit)
			.hold(&self.tree, &self.tracked)?;
		GitError::at(&self.directory, |_| filling.keep())?;
		self.lead()
	}

	fn is_led(&self, link: &Path) -> bool {
		self.link_map.get(link).is_some_and(|target| {
			fs::read_link(self.root.join(link)).is_ok_and(|found| found == *target)
		})
	}

	fn lead(&self) -> Result<(), GitError> {
		self.link_map.iter().try_for_each(|(link, target)| {
			GitError::at(&self.root.join(link), |place| {
				fs::remove_file(place)?;
				symlink(target, place)
			})
		})
	}

	pub fn led(self, link_map: BTreeMap<PathBuf, PathBuf>) -> Result<Self, GitError> {
		let snapshot = Self { link_map, ..self };
		snapshot.lead()?;
		Ok(snapshot)
	}

	pub fn listing(&self, git: &Git<'_>) -> Result<WorktreeListing, GitError> {
		let listing = worktree::listed_tree(
			&git.with_root(self.root.clone()),
			Some(&kept_index(&self.directory)),
			None,
		)?;
		if self.link_map.is_empty() {
			return Ok(listing);
		}
		let entry_list = listing.tree.iter().map(|(path, entry)| {
			let original = self.tracked.get(path).filter(|_| self.is_led(path));
			(path.to_path_buf(), *original.unwrap_or(entry))
		});
		Ok(WorktreeListing::new(
			Tree::from_entry_list(entry_list.collect()),
			listing.untracked_set.clone(),
		))
	}

	pub fn open(
		git: &Git<'_>,
		tree: &ObjectId,
		commit: Option<&ObjectId>,
		directory: &Path,
	) -> Result<Self, GitError> {
		let tracked = git.commit_tree(tree)?;
		let place = GitError::at(directory, |path| absolute(path))?;
		let root = place.join("tree");
		GitError::at(&root, |path| fs::create_dir_all(path))?;
		let snapshot = Self {
			_lock: GitError::at(&place.join("lock"), LockFile::exclusive)?,
			commit: commit.copied(),
			directory: place,
			link_map: BTreeMap::new(),
			root,
			tracked,
			tree: *tree,
		};
		snapshot.fill(git)?;
		Ok(snapshot)
	}

	pub fn place(&self, path: &Path, content: &[u8]) -> io::Result<()> {
		placement::place(&self.root, &self.tracked, path, content)
	}

	#[must_use]
	pub fn root(&self) -> &Path {
		&self.root
	}

	pub fn unmoved_set(
		&self,
		git: &Git<'_>,
		path_list: &[PathBuf],
	) -> Result<BTreeSet<PathBuf>, GitError> {
		git.with_root(self.root.clone())
			.unmoved_set(&self.tracked, path_list)
	}
}
