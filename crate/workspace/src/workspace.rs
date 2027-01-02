use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use environment::Caller;
use setting::Project;
use tree::{Git, GitError, ObjectId, Snapshot, WorktreeListing};

use crate::dart_state::placed_dart_state;
use crate::disk_listing::disk_listing;
use crate::file_failure::at;
use crate::free_snapshot::free_snapshot;
use crate::own_link::led_link_map;
use crate::placed_folder::placed_folder;
use crate::placed_neighbor::placed_neighbor_list;
use crate::project_path::project_path;
use crate::{
	BaseTree, CacheFolder, CopyRequest, ListingSource, RepositoryFolder, SettingFile, ShellState,
	Target, View,
};

#[derive(Debug)]
pub struct Workspace {
	pub base: Option<BaseTree>,
	pub cache: CacheFolder,
	pub caller: Caller,
	pub disk_at_start: OnceLock<Option<WorktreeListing>>,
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

	pub fn disk_at_start(&self) -> Option<&WorktreeListing> {
		self.disk_at_start.get_or_init(|| self.disk().ok()).as_ref()
	}

	fn is_in_the_tree(&self, path: &Path) -> bool {
		let tree = &self.listing.tree;
		tree.contains(path) || tree.submodule_around(path).is_some()
	}

	#[must_use]
	pub fn is_judged_tree(&self, disk: &WorktreeListing) -> bool {
		disk.tree == self.listing.tree
	}

	#[must_use]
	pub const fn is_worktree(&self) -> bool {
		matches!(self.target, Target::Message(_) | Target::Worktree)
	}

	fn place_each(&self, snapshot: &Snapshot, ignored_list: &[PathBuf]) -> Result<(), GitError> {
		ignored_list
			.iter()
			.try_for_each(|path| at(path, |ignored| self.place_ignored(snapshot, ignored)))
	}

	fn place_environment(&self, snapshot: &Snapshot, environment: &Path) -> io::Result<()> {
		let Ok(name) = environment.strip_prefix(&self.root) else {
			return Ok(());
		};
		let copy = snapshot.root().join(name);
		let is_apart = name.as_os_str().is_empty()
			|| self.is_in_the_tree(name)
			|| self.listing.tree.has_folder(name)
			|| fs::symlink_metadata(&copy).is_ok()
			|| !environment.is_dir()
			|| is_behind_a_link(snapshot.root(), name);
		if is_apart {
			return Ok(());
		}
		placed_folder(environment, &copy)
	}

	fn place_ignored(&self, snapshot: &Snapshot, path: &Path) -> io::Result<()> {
		let Some(inner) = project_path(Path::new(""), path)
			.filter(|inner| !self.is_in_the_tree(inner) && !leads_out(snapshot.root(), inner))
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

	pub fn refill(&self, snapshot: &Snapshot, request: &CopyRequest) -> Result<(), GitError> {
		let Some(git) = &self.git else {
			return at(&self.root, |_| Err(without_tree()));
		};
		snapshot.fill(git)?;
		self.surround(snapshot, request)
	}

	pub fn snapshot(&self, request: &CopyRequest) -> Result<Option<Snapshot>, GitError> {
		let (Some(git), Some(tree_id)) = (&self.git, &self.tree_id) else {
			return at(&self.root, |_| Err(without_tree()));
		};
		let Some(found) = free_snapshot(git, tree_id, &self.repository.snapshot())? else {
			return Ok(None);
		};
		if request.forgets_state {
			found.forget_state()?;
			found.fill(git)?;
		}
		let link_map = at(&self.root, |_| led_link_map(&self.view()))?;
		let snapshot = found.led(link_map)?;
		self.surround(&snapshot, request)?;
		Ok(Some(snapshot))
	}

	fn surround(&self, snapshot: &Snapshot, request: &CopyRequest) -> Result<(), GitError> {
		for environment in &request.environment_list {
			at(environment, |folder| {
				self.place_environment(snapshot, folder)
			})?;
		}
		self.place_each(snapshot, &request.ignored_list)?;
		at(snapshot.root(), |copy| {
			placed_dart_state(&self.listing.tree, &self.root, copy)?;
			placed_neighbor_list(copy, &self.root, &request.neighbor_list)
		})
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

fn is_behind_a_link(copy: &Path, name: &Path) -> bool {
	name.ancestors()
		.skip(1)
		.any(|folder| copy.join(folder).is_symlink())
}

fn leads_out(copy: &Path, name: &Path) -> bool {
	let place = copy.join(name);
	let nearest = place
		.ancestors()
		.skip(1)
		.find_map(|folder| fs::canonicalize(folder).ok());
	let root = fs::canonicalize(copy).ok();
	nearest
		.zip(root)
		.is_none_or(|(folder, inside)| !folder.starts_with(inside))
}

fn without_tree() -> io::Error {
	io::Error::new(
		ErrorKind::InvalidInput,
		"a snapshot is made of the index or of a commit, not of the worktree",
	)
}
