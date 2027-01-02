use std::cell::{Cell, RefCell};
use std::env::join_paths;
use std::io;
use std::path::Path;

use setting::ShellSetting;
use shell::{ShellEnv, ShellError, ShellRequest, build_env, cached_env, inherited_env};
use tree::{GitError, Snapshot};

use crate::absent_shell::is_on_a_server;
use crate::disk_listing::disk_listing;
use crate::free_snapshot::awaited_snapshot;
use crate::judged_tree::JudgedTree;
use crate::open_error::OpenErrorKind;
use crate::wanted_shell::WantedShell;
use crate::{
	AbsentShell, Host, ListingSource, OpenError, ProjectPlace, RepositoryFolder, ShellState, View,
};

const NOTICE: &str = "building the dev shell";
const SNAPSHOT_NOTICE: &str = "waiting for a free copy of the files, other runs use them all";
const SEARCH_PATH: &str = "PATH";
const SHELL_VARIABLE: &str = "CHECK_SHELL";

struct Answer {
	built: Result<ShellEnv, ShellError>,
	key: String,
}

pub(crate) struct DevShell<'open> {
	answer: RefCell<Option<Answer>>,
	has_built: Cell<bool>,
	host: &'open Host<'open>,
	is_announced: Cell<bool>,
	is_full: bool,
	listing_source: ListingSource,
	place: &'open ProjectPlace,
	repository: &'open RepositoryFolder,
}

impl<'open> DevShell<'open> {
	fn build(
		&self,
		wanted: &WantedShell<'_>,
		root: &Path,
		current_key: &dyn Fn(&Path) -> Option<String>,
	) -> Result<ShellEnv, ShellError> {
		if !wanted.is_command() && !self.is_announced.replace(true) {
			(self.host.notice)(NOTICE);
		}
		self.with_request(wanted, root, |request| {
			build_env(
				self.host.capture,
				request,
				&|name| {
					if wanted.is_command() && name == SEARCH_PATH {
						join_paths(self.host.caller.known_folder_list()).ok()
					} else {
						self.host.caller.searched(name)
					}
				},
				current_key,
			)
		})
	}

	fn built(
		&self,
		judged: Option<&JudgedTree>,
		setting: &ShellSetting,
		wanted: &WantedShell<'_>,
	) -> Result<ShellEnv, ShellError> {
		let from_worktree = || {
			self.build(wanted, &self.place.root, &|_| {
				if wanted.is_command() {
					Some(wanted.key.clone())
				} else {
					self.disk_key(setting)
				}
			})
		};
		let Some(tree) = judged.filter(|_| !wanted.is_command()) else {
			return from_worktree();
		};
		let is_on_disk = || self.disk_key(setting).as_ref() == Some(&wanted.key);
		if is_on_disk() {
			let built = from_worktree();
			if built.is_ok() || is_on_disk() {
				return built;
			}
		}
		self.built_in_snapshot(tree, wanted)
	}

	fn built_in_snapshot(
		&self,
		judged: &JudgedTree,
		wanted: &WantedShell<'_>,
	) -> Result<ShellEnv, ShellError> {
		let snapshot = self
			.snapshot(judged)
			.map_err(|error| ShellError::new(&error.to_string()))?;
		let root = snapshot.root();
		let env = self.with_request(wanted, root, cached_env).map_or_else(
			|| self.build(wanted, root, &|_| Some(wanted.key.clone())),
			Ok,
		)?;
		Ok(self
			.cached(wanted)
			.unwrap_or_else(|| env.rebased(root, &self.place.root)))
	}

	fn built_once(
		&self,
		judged: Option<&JudgedTree>,
		setting: &ShellSetting,
		wanted: &WantedShell<'_>,
	) -> Result<ShellEnv, ShellError> {
		let known = self
			.answer
			.borrow()
			.as_ref()
			.filter(|answer| answer.key == wanted.key)
			.map(|answer| answer.built.clone());
		known.unwrap_or_else(|| {
			self.has_built.set(true);
			let built = self.built(judged, setting, wanted);
			drop(self.answer.replace(Some(Answer {
				built: built.clone(),
				key: wanted.key.clone(),
			})));
			built
		})
	}

	pub(crate) fn cached(&self, wanted: &WantedShell<'_>) -> Option<ShellEnv> {
		self.with_request(wanted, &self.place.root, cached_env)
	}

	fn disk_key(&self, setting: &ShellSetting) -> Option<String> {
		let git = self
			.place
			.git
			.as_ref()
			.map(|git| (git, &self.listing_source));
		let root = &self.place.root;
		let listing = disk_listing(git, root, &self.repository.draft()).ok()?;
		let view = View::of(self.place, &listing, true);
		self.wanted(&view, setting).ok()?.map(|wanted| wanted.key)
	}

	pub(crate) fn is_strict(&self) -> bool {
		self.is_full || is_on_a_server(self.host.caller)
	}

	pub(crate) const fn new(
		host: &'open Host<'open>,
		place: &'open ProjectPlace,
		repository: &'open RepositoryFolder,
		is_full: bool,
		listing_source: ListingSource,
	) -> Self {
		Self {
			answer: RefCell::new(None),
			has_built: Cell::new(false),
			host,
			is_announced: Cell::new(false),
			is_full,
			listing_source,
			place,
			repository,
		}
	}

	fn snapshot(&self, judged: &JudgedTree) -> Result<Snapshot, GitError> {
		let git = self
			.place
			.git
			.as_ref()
			.ok_or_else(|| GitError::WithoutWorktree {
				git_dir: self.place.root.clone(),
			})?;
		let is_told = Cell::new(false);
		awaited_snapshot(git, judged, &self.repository.snapshot(), &|| {
			if !is_told.replace(true) {
				(self.host.notice)(SNAPSHOT_NOTICE);
			}
			(self.host.pause)()
		})
	}

	fn sourced_state(
		&self,
		view: &View<'_>,
		judged: Option<&JudgedTree>,
		setting: &ShellSetting,
	) -> Result<ShellState, OpenError> {
		let Some(wanted) = self
			.wanted(view, setting)
			.map_err(|error| unreadable(&error))?
		else {
			return Ok(ShellState::None);
		};
		if let Some(env) = self.cached(&wanted) {
			return Ok(ShellState::Ready(env));
		}
		if let Some(absent) = AbsentShell::of(wanted.origin, view, self.host.caller) {
			return Ok(if self.is_strict() {
				ShellState::Failed(absent.error(self.is_full))
			} else {
				ShellState::Absent(absent)
			});
		}
		Ok(self
			.built_once(judged, setting, &wanted)
			.map_or_else(ShellState::Failed, ShellState::Ready))
	}

	pub(crate) fn state(
		&self,
		view: &View<'_>,
		judged: Option<&JudgedTree>,
		setting: &ShellSetting,
	) -> Result<ShellState, OpenError> {
		let caller = self.host.caller;
		let asked = caller
			.variable(SHELL_VARIABLE)
			.unwrap_or_default()
			.to_string_lossy();
		match &*asked {
			"" => self.sourced_state(view, judged, setting),
			"off" => Ok(ShellState::None),
			"inherit" => Ok(ShellState::Ready(inherited_env(&caller.variable_map))),
			other => Err(unknown_rule(other)),
		}
	}

	pub(crate) fn take_has_built(&self) -> bool {
		self.has_built.take()
	}

	pub(crate) fn wanted<'setting>(
		&self,
		view: &View<'_>,
		setting: &'setting ShellSetting,
	) -> io::Result<Option<WantedShell<'setting>>> {
		WantedShell::of(view, setting, self.host.caller)
	}

	fn with_request<Output>(
		&self,
		wanted: &WantedShell<'_>,
		root: &Path,
		work: impl FnOnce(&ShellRequest<'_>) -> Output,
	) -> Output {
		work(&ShellRequest {
			built_after: self.host.shell_built_after,
			directory: &self.repository.shell(),
			given_list: &wanted.given_list,
			key: &wanted.key,
			origin: wanted.origin,
			program: self.host.running.as_deref(),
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
