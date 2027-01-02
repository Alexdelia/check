use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use environment::Caller;
use setting::Project;
use tree::{Git, GitError, ObjectId, Snapshot, WorktreeListing};

use crate::disk_listing::disk_listing;
use crate::file_failure::at;
use crate::free_snapshot::free_snapshot;
use crate::judged_tree::JudgedTree;
use crate::own_link::led_link_map;
use crate::project_path::project_path;
use crate::{
	BaseTree, CacheFolder, ListingSource, RepositoryFolder, SettingFile, ShellState, Target, View,
};

#[derive(Debug)]
pub struct Workspace {
	pub base: Option<BaseTree>,
	pub cache: CacheFolder,
	pub caller: Caller,
	pub git: Option<Git<'static>>,
	pub head: Option<ObjectId>,
	pub is_default_branch: bool,
	pub is_strict: bool,
	pub listing: WorktreeListing,
	pub listing_source: ListingSource,
	pub project: Project,
	pub repository: RepositoryFolder,
	pub root: PathBuf,
	pub setting: SettingFile,
	pub shell: ShellState,
	pub shell_changed: bool,
	pub target: Target,
	pub tree_id: Option<ObjectId>,
	pub warning_list: Vec<String>,
}

impl Workspace {
	pub fn disk(&self) -> Result<WorktreeListing, GitError> {
		disk_listing(
			self.git.as_ref().map(|git| (git, &self.listing_source)),
			&self.root,
			&self.repository.draft(),
		)
	}

	fn is_in_the_tree(&self, path: &Path) -> bool {
		let tree = &self.listing.tree;
		tree.contains(path) || tree.submodule_around(path).is_some()
	}

	#[must_use]
	pub const fn is_worktree(&self) -> bool {
		matches!(self.target, Target::Message(_) | Target::Worktree)
	}

	fn judged_tree(&self) -> Option<JudgedTree> {
		let is_commit = matches!(self.target, Target::Commit(_));
		self.tree_id.map(|id| JudgedTree {
			commit: self.head.filter(|_| is_commit),
			id,
		})
	}

	fn place_each(&self, snapshot: &Snapshot, ignored_list: &[PathBuf]) -> Result<(), GitError> {
		ignored_list
			.iter()
			.try_for_each(|path| at(path, |ignored| self.place_ignored(snapshot, ignored)))
	}

	fn place_ignored(&self, snapshot: &Snapshot, path: &Path) -> io::Result<()> {
		let Some(inner) =
			project_path(Path::new(""), path).filter(|inner| !self.is_in_the_tree(inner))
		else {
			return Ok(());
		};
		let source = self.root.join(&inner);
		let permissions = match fs::metadata(&source) {
			Err(error) if !is_absence(&error) => return Err(error),
			Ok(metadata) if metadata.is_file() => metadata.permissions(),
			Err(_) | Ok(_) => return Ok(()),
		};
		snapshot.place(&inner, &fs::read(source)?)?;
		fs::set_permissions(snapshot.root().join(inner), permissions)
	}

	pub fn refill(&self, snapshot: &Snapshot, ignored_list: &[PathBuf]) -> Result<(), GitError> {
		let Some(git) = &self.git else {
			return at(&self.root, |_| Err(without_tree()));
		};
		snapshot.fill(git)?;
		self.place_each(snapshot, ignored_list)
	}

	pub fn snapshot(&self, ignored_list: &[PathBuf]) -> Result<Option<Snapshot>, GitError> {
		let (Some(git), Some(judged)) = (&self.git, self.judged_tree()) else {
			return at(&self.root, |_| Err(without_tree()));
		};
		let Some(found) = free_snapshot(git, &judged, &self.repository.snapshot())? else {
			return Ok(None);
		};
		let link_map = at(&self.root, |_| led_link_map(&self.view()))?;
		let snapshot = found.led(link_map)?;
		self.place_each(&snapshot, ignored_list)?;
		Ok(Some(snapshot))
	}

	#[must_use]
	pub fn view(&self) -> View<'_> {
		View {
			git: self.git.as_ref(),
			is_disk: self.is_worktree(),
			listing: &self.listing,
			place: &self.root,
			worktree: &self.root,
		}
	}

	#[must_use]
	pub fn view_of<'view>(
		&'view self,
		listing: &'view WorktreeListing,
		place: &'view Path,
	) -> View<'view> {
		View {
			git: self.git.as_ref(),
			is_disk: place == self.root,
			listing,
			place,
			worktree: &self.root,
		}
	}
}

fn is_absence(error: &io::Error) -> bool {
	matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound)
}

fn without_tree() -> io::Error {
	io::Error::new(
		ErrorKind::InvalidInput,
		"a snapshot is made of the index or of a commit, not of the worktree",
	)
}
