use std::path::{Path, PathBuf};

use setting::Project;
use tree::{Git, GitError, ObjectId, Snapshot, WorktreeListing};

use crate::{BaseTree, CacheFolder, RepositoryFolder, ShellState, Target, View};

#[derive(Debug)]
pub struct Workspace {
	pub base: Option<BaseTree>,
	pub cache: CacheFolder,
	pub git: Option<Git<'static>>,
	pub head: Option<ObjectId>,
	pub is_default_branch: bool,
	pub listing: WorktreeListing,
	pub project: Project,
	pub repository: RepositoryFolder,
	pub root: PathBuf,
	pub shell: ShellState,
	pub shell_changed: bool,
	pub target: Target,
	pub tree_id: Option<ObjectId>,
	pub warning_list: Vec<String>,
}

impl Workspace {
	pub fn disk(&self) -> Result<WorktreeListing, GitError> {
		unimplemented!()
	}

	#[must_use]
	pub fn is_worktree(&self) -> bool {
		matches!(self.target, Target::Message(_) | Target::Worktree)
	}

	pub fn snapshot(&self, _ignored_list: &[PathBuf]) -> Result<Snapshot, GitError> {
		unimplemented!()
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
			is_disk: true,
			listing,
			place,
			worktree: &self.root,
		}
	}
}
