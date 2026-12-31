use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::io;
use std::path::Path;

use setting::ShellSetting;
use shell::{ShellEnv, ShellError, ShellRequest, build_env, cached_env, has_nix, inherited_env};
use tree::{GitError, ObjectId, Snapshot};

use crate::disk_listing::disk_listing;
use crate::free_snapshot::awaited_snapshot;
use crate::open_error::OpenErrorKind;
use crate::shell_source::shell_key;
use crate::{Host, ListingSource, OpenError, ProjectPlace, RepositoryFolder, ShellState, View};

const NOTICE: &str = "building the dev shell";
const SNAPSHOT_NOTICE: &str = "waiting for a free copy of the files, other runs use them all";
const SHELL_VARIABLE: &str = "CHECK_SHELL";

pub(crate) struct DevShell<'open> {
	failure: RefCell<Option<(String, ShellError)>>,
	has_built: Cell<bool>,
	host: &'open Host<'open>,
	is_announced: Cell<bool>,
	listing_source: ListingSource,
	place: &'open ProjectPlace,
	repository: &'open RepositoryFolder,
}

impl<'open> DevShell<'open> {
	fn build(
		&self,
		request: &ShellRequest<'_>,
		current_key: &dyn Fn(&Path) -> Option<String>,
	) -> Result<ShellEnv, ShellError> {
		let caller = |name: &str| self.host.caller.variable(name).map(OsStr::to_owned);
		if has_nix(&caller) && !self.is_announced.replace(true) {
			(self.host.notice)(NOTICE);
		}
		build_env(self.host.capture, request, &caller, current_key)
	}

	fn built(
		&self,
		tree_id: Option<&ObjectId>,
		setting: &ShellSetting,
		key: &str,
	) -> Result<ShellEnv, ShellError> {
		let from_worktree = || {
			self.with_request(setting, key, &self.place.root, |request| {
				self.build(request, &|_| self.disk_key(setting))
			})
		};
		let Some(tree) = tree_id else {
			return from_worktree();
		};
		let is_on_disk = || self.disk_key(setting).as_deref() == Some(key);
		if is_on_disk() {
			let built = from_worktree();
			if built.is_ok() || is_on_disk() {
				return built;
			}
		}
		self.built_in_snapshot(tree, setting, key)
	}

	fn built_in_snapshot(
		&self,
		tree_id: &ObjectId,
		setting: &ShellSetting,
		key: &str,
	) -> Result<ShellEnv, ShellError> {
		let snapshot = self.snapshot(tree_id).map_err(|error| ShellError {
			message: error.to_string(),
			output: String::new(),
			place: None,
		})?;
		let env = self.with_request(setting, key, snapshot.root(), |request| {
			cached_env(request).map_or_else(|| self.build(request, &|_| Some(key.to_owned())), Ok)
		})?;
		Ok(self
			.cached(setting, key)
			.unwrap_or_else(|| env.rebased(snapshot.root(), &self.place.root)))
	}

	pub(crate) fn cached(&self, setting: &ShellSetting, key: &str) -> Option<ShellEnv> {
		self.with_request(setting, key, &self.place.root, cached_env)
	}

	fn disk_key(&self, setting: &ShellSetting) -> Option<String> {
		let git = self
			.place
			.git
			.as_ref()
			.map(|git| (git, &self.listing_source));
		let root = &self.place.root;
		let listing = disk_listing(git, root, &self.repository.draft()).ok()?;
		shell_key(&View::of(self.place, &listing, true), setting).ok()
	}

	pub(crate) fn new(
		host: &'open Host<'open>,
		place: &'open ProjectPlace,
		repository: &'open RepositoryFolder,
	) -> Self {
		Self {
			failure: RefCell::new(None),
			has_built: Cell::new(false),
			host,
			is_announced: Cell::new(false),
			listing_source: ListingSource::new(repository, &place.root, host.caller),
			place,
			repository,
		}
	}

	fn nix_state(
		&self,
		view: &View<'_>,
		tree_id: Option<&ObjectId>,
		setting: &ShellSetting,
	) -> Result<ShellState, OpenError> {
		let key = shell_key(view, setting).map_err(|error| unreadable(&error))?;
		if let Some(env) = self.cached(setting, &key) {
			return Ok(ShellState::Ready(env));
		}
		let known = self.failure.take().filter(|(failed, _)| *failed == key);
		let built = known.map_or_else(
			|| {
				self.has_built.set(true);
				self.built(tree_id, setting, &key)
			},
			|(_, error)| Err(error),
		);
		Ok(match built {
			Ok(env) => ShellState::Ready(env),
			Err(error) => {
				drop(self.failure.replace(Some((key, error.clone()))));
				ShellState::Failed(error)
			}
		})
	}

	fn snapshot(&self, tree_id: &ObjectId) -> Result<Snapshot, GitError> {
		let git = self
			.place
			.git
			.as_ref()
			.ok_or_else(|| GitError::WithoutWorktree {
				git_dir: self.place.root.clone(),
			})?;
		let is_told = Cell::new(false);
		awaited_snapshot(git, tree_id, &self.repository.snapshot(), &|| {
			if !is_told.replace(true) {
				(self.host.notice)(SNAPSHOT_NOTICE);
			}
			(self.host.pause)()
		})
	}

	pub(crate) fn state(
		&self,
		view: &View<'_>,
		tree_id: Option<&ObjectId>,
		setting: &ShellSetting,
	) -> Result<ShellState, OpenError> {
		let caller = self.host.caller;
		let asked = caller
			.variable(SHELL_VARIABLE)
			.unwrap_or_default()
			.to_string_lossy();
		match &*asked {
			"" if setting.nix => self.nix_state(view, tree_id, setting),
			"" | "off" => Ok(ShellState::None),
			"inherit" => Ok(ShellState::Ready(inherited_env(&caller.variable_map))),
			other => Err(unknown_rule(other)),
		}
	}

	pub(crate) fn take_has_built(&self) -> bool {
		self.has_built.take()
	}

	fn with_request<Output>(
		&self,
		setting: &ShellSetting,
		key: &str,
		root: &Path,
		work: impl FnOnce(&ShellRequest<'_>) -> Output,
	) -> Output {
		work(&ShellRequest {
			attribute: setting.attribute.as_deref(),
			built_after: self.host.shell_built_after,
			directory: &self.repository.shell(),
			key,
			root,
			temporary: &self.repository.temporary(),
		})
	}
}

fn unknown_rule(value: &str) -> OpenError {
	OpenError::new(
		OpenErrorKind::Setting,
		format!("unknown value '{value}' of the variable {SHELL_VARIABLE}"),
	)
	.with_help("inherit, off, or leave it out")
}

fn unreadable(error: &io::Error) -> OpenError {
	OpenError::new(
		OpenErrorKind::System,
		format!("cannot read the files of the dev shell: {error}"),
	)
}
