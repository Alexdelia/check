use std::path::{Path, PathBuf};

use capture::both;
use environment::Caller;
use setting::{FILE_NAME, Project, ShellSetting, lenient_shell};
use tree::Tree;

use crate::base_project::BaseProject;
use crate::base_reading::{BaseReading, base_view};
use crate::dev_shell::DevShell;
use crate::loaded_project::{configured_base, loaded_project, setting_text};
use crate::pinned_program::pinned_program;
use crate::project_place::ProjectPlace;
use crate::shared_content::SharedContent;
use crate::shell_change::{ShellSide, is_shell_changed};
use crate::shell_source::FLAKE_FILE_LIST;
use crate::target_tree::TargetTree;
use crate::{
	BaseTree, Host, OpenError, OpenRequest, Opening, RepositoryFolder, ShellState, View, Workspace,
};

const ATTEMPT_COUNT: usize = 3;
const PINNED_VARIABLE: &str = "CHECK_PINNED";

pub(crate) struct Opener<'open> {
	pub dev_shell: DevShell<'open>,
	pub host: &'open Host<'open>,
	pub place: &'open ProjectPlace,
	pub repository: &'open RepositoryFolder,
	pub request: &'open OpenRequest,
}

struct Guess {
	configured: Option<String>,
	reading: Result<BaseReading, OpenError>,
}

struct Judged {
	base: Option<BaseTree>,
	is_default_branch: bool,
	shell_changed: bool,
	warning: Option<String>,
}

impl Opener<'_> {
	fn asked_shell(&self, view: &View<'_>) -> Result<ShellSetting, OpenError> {
		let file = Path::new(FILE_NAME);
		if matches!(setting_text(view, file), Ok(None)) {
			return Err(OpenError::missing(&self.place.root.display().to_string()));
		}
		Ok(lenient_shell(file, &|path| setting_text(view, path)))
	}

	fn attempt(&self, target: &TargetTree) -> Result<Opening, OpenError> {
		let view = self.view(target);
		let asked = self.asked_shell(&view)?;
		let mut shell = self
			.dev_shell
			.state(&view, target.tree_id.as_ref(), &asked)?;
		if let Some(program) = pinned(self.host, &shell) {
			return Ok(Opening::Pinned(program));
		}
		let shared = SharedContent::new(self.repository.scan());
		let (loaded, guess) = both(
			|| loaded_project(&view, &shared),
			|| self.guess(target, &view, &shared),
		);
		let project = loaded?;
		if project.shell != asked {
			shell = self
				.dev_shell
				.state(&view, target.tree_id.as_ref(), &project.shell)?;
			if let Some(program) = pinned(self.host, &shell) {
				return Ok(Opening::Pinned(program));
			}
		}
		let reading = if guess.configured == project.base {
			guess.reading
		} else {
			self.reading(target, &view, &shared, project.base.as_deref())
		}?;
		let judged = self.judged(&view, &project, &shell, reading);
		Ok(Opening::Ready(Box::new(
			self.workspace(target, project, shell, judged),
		)))
	}

	fn guess(&self, target: &TargetTree, view: &View<'_>, shared: &SharedContent) -> Guess {
		let configured = configured_base(view);
		Guess {
			reading: self.reading(target, view, shared, configured.as_deref()),
			configured,
		}
	}

	fn judged(
		&self,
		view: &View<'_>,
		project: &Project,
		shell: &ShellState,
		reading: BaseReading,
	) -> Judged {
		let mut judged = Judged {
			base: None,
			is_default_branch: reading.is_default_branch,
			shell_changed: false,
			warning: reading.warning,
		};
		let Some(found) = reading.found else {
			return judged;
		};
		let base_project = BaseProject::new(&found, &view.listing.tree, project);
		judged.shell_changed = is_shell_changed(
			&self.dev_shell,
			ShellSide {
				setting: &base_project.shell,
				view: base_view(view, &found.listing),
			},
			ShellSide {
				setting: &project.shell,
				view: *view,
			},
			shell,
		);
		judged.base = Some(BaseTree {
			commit: found.base.commit,
			definition: base_project.definition,
			name: found.base.name,
			tree: found.listing.tree,
		});
		judged
	}

	fn moved(&self, target: &TargetTree, has_failed: bool) -> Option<TargetTree> {
		let has_waited = self.dev_shell.take_has_built();
		if target.tree_id.is_some() || !(has_failed || has_waited) {
			return None;
		}
		TargetTree::read(self.place, &self.request.target, &self.repository.draft())
			.ok()
			.filter(|fresh| fresh.listing != target.listing)
	}

	pub(crate) fn opening(&self) -> Result<Opening, OpenError> {
		let ledger = self.repository.draft();
		ledger.sweep(&self.place.root, &|| {
			self.place
				.git
				.as_ref()
				.map_or_else(|| Some(Tree::default()), |git| git.index_tree(None).ok())
		});
		let mut target = TargetTree::read(self.place, &self.request.target, &ledger)?;
		for _ in 1..ATTEMPT_COUNT {
			let outcome = self.attempt(&target);
			let Some(fresh) = self.moved(&target, outcome.is_err()) else {
				return outcome;
			};
			target = fresh;
		}
		self.attempt(&target)
	}

	fn reading(
		&self,
		target: &TargetTree,
		view: &View<'_>,
		shared: &SharedContent,
		configured: Option<&str>,
	) -> Result<BaseReading, OpenError> {
		BaseReading::new(
			self.place.git.as_ref(),
			self.request,
			target,
			view,
			shared,
			configured,
		)
	}

	fn view<'view>(&'view self, target: &'view TargetTree) -> View<'view> {
		View {
			git: self.place.git.as_ref(),
			is_disk: target.tree_id.is_none(),
			listing: &target.listing,
			place: &self.place.root,
			worktree: &self.place.root,
		}
	}

	fn workspace(
		&self,
		target: &TargetTree,
		project: Project,
		shell: ShellState,
		judged: Judged,
	) -> Workspace {
		let warning_list = project
			.warning_list
			.iter()
			.cloned()
			.chain(untracked_warning(target, &project.shell))
			.chain(absent_warning(&target.absent_list))
			.chain(judged.warning)
			.collect();
		Workspace {
			base: judged.base,
			cache: self.host.cache.clone(),
			git: self.place.git.clone(),
			head: target.head,
			is_default_branch: judged.is_default_branch,
			listing: target.listing.clone(),
			project,
			repository: self.repository.clone(),
			root: self.place.root.clone(),
			shell,
			shell_changed: judged.shell_changed,
			target: self.request.target.clone(),
			tree_id: target.tree_id,
			warning_list,
		}
	}
}

fn absent_warning(absent_list: &[PathBuf]) -> Option<String> {
	if absent_list.is_empty() {
		return None;
	}
	let name_list: Vec<String> = absent_list
		.iter()
		.map(|path| path.display().to_string())
		.collect();
	let named = name_list.join(" ");
	Some(format!(
		"submodule {named} judged as an empty folder, its commit is not here: git submodule update --init --recursive"
	))
}

fn is_pinned_already(caller: &Caller) -> bool {
	caller
		.variable(PINNED_VARIABLE)
		.is_some_and(|value| !value.is_empty())
}

fn pinned(host: &Host<'_>, shell: &ShellState) -> Option<PathBuf> {
	match (host.running.as_ref(), shell) {
		(Some(running), ShellState::Ready(env)) if !is_pinned_already(host.caller) => {
			pinned_program(running, &env.path_list)
		}
		_ => None,
	}
}

fn untracked_warning(target: &TargetTree, setting: &ShellSetting) -> Option<String> {
	let untracked_list: Vec<&str> = FLAKE_FILE_LIST
		.into_iter()
		.filter(|name| setting.nix && target.listing.untracked_set.contains(Path::new(name)))
		.collect();
	untracked_list.first().map(|first| {
		format!(
			"{first} is not tracked by git: git add --intent-to-add {list}",
			list = untracked_list.join(" ")
		)
	})
}
