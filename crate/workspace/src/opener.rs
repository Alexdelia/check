use capture::both;
use environment::Caller;
use setting::{Project, ShellSetting, lenient_shell};
use tree::{Tree, WorktreeListing};

use crate::absent_setting::AbsentSetting;
use crate::base_project::BaseProject;
use crate::base_reading::{BaseReading, base_view};
use crate::dev_shell::DevShell;
use crate::nested_setting::nested_warning;
use crate::pinned_program::pinned_program;
use crate::project_reader::{ProjectReader, setting_text};
use crate::setting_choice::{ChosenSetting, SettingChoice};
use crate::setting_source::{SettingSource, staged_beside_message};
use crate::shared_content::SharedContent;
use crate::shell_change::{ShellSide, is_shell_changed};
use crate::target_tree::TargetTree;
use crate::target_warning::target_warning_list;
use crate::unreadable_setting::unreadable_setting;
use crate::used_setting::{keep_used_setting, used_setting};
use crate::{
	BaseTree, Host, ListingSource, OpenError, OpenRequest, Opening, PinnedOpening, ProjectPlace,
	RepositoryFolder, SettingFile, SettingOrigin, ShellState, View, Workspace,
};

const ATTEMPT_COUNT: usize = 3;
const PINNED_VARIABLE: &str = "CHECK_PINNED";

pub(crate) struct Opener<'open> {
	pub dev_shell: DevShell<'open>,
	pub host: &'open Host<'open>,
	pub listing_source: ListingSource,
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

struct UsedSetting {
	file: SettingFile,
	project: Project,
	warning_list: Vec<String>,
}

impl UsedSetting {
	fn new(view: &View<'_>, project: Project, chosen: ChosenSetting) -> Self {
		Self {
			warning_list: chosen
				.warning
				.into_iter()
				.chain(nested_warning(view, &project, &chosen.file))
				.collect(),
			file: chosen.file,
			project,
		}
	}
}

impl Opener<'_> {
	fn asked_shell(&self, view: &View<'_>, file: &SettingFile) -> Result<ShellSetting, OpenError> {
		if matches!(setting_text(view, &file.path), Ok(None)) {
			return Err(AbsentSetting {
				file,
				remembered: used_setting(self.repository),
				request: self.request,
				view: *view,
			}
			.error());
		}
		Ok(lenient_shell(&file.path, &|path| setting_text(view, path)))
	}

	fn attempt(&self, target: &TargetTree) -> Result<Opening, OpenError> {
		let judged_view = View::of(self.place, &target.listing, target.tree_id.is_none());
		let staged = staged_beside_message(judged_view.git, self.host.caller, &self.request.target);
		let SettingSource { chosen, view } = self.source(judged_view, staged.as_ref())?;
		let asked = self.asked_shell(&view, &chosen.file)?;
		let tree_id = target.tree_id.as_ref();
		let mut shell = self.dev_shell.state(&judged_view, tree_id, &asked)?;
		if let Some(pinned) = self.pinned(&shell, &chosen.file) {
			return Ok(Opening::Pinned(pinned));
		}
		let reader = ProjectReader {
			file: &chosen.file.path,
			shared: SharedContent::new(self.repository.scan()),
		};
		let (loaded, guess) = both(
			|| reader.project(&view),
			|| self.guess(target, &view, &reader),
		);
		let project = loaded?;
		if project.shell != asked {
			shell = self
				.dev_shell
				.state(&judged_view, tree_id, &project.shell)?;
			if let Some(pinned) = self.pinned(&shell, &chosen.file) {
				return Ok(Opening::Pinned(pinned));
			}
		}
		let reading = if guess.configured == project.base {
			guess.reading
		} else {
			BaseReading::new(
				self.request,
				target,
				&view,
				&reader,
				project.base.as_deref(),
				&self.repository.tree(),
			)
		}?;
		let judged = self.judged(&judged_view, &project, &shell, reading);
		keep_used_setting(self.repository, self.place, self.request, &chosen.file);
		let used = UsedSetting::new(&view, project, chosen);
		Ok(Opening::Ready(Box::new(
			self.workspace(target, used, shell, judged),
		)))
	}

	fn guess(&self, target: &TargetTree, view: &View<'_>, reader: &ProjectReader<'_>) -> Guess {
		let configured = reader.configured_base(view);
		Guess {
			reading: BaseReading::new(
				self.request,
				target,
				view,
				reader,
				configured.as_deref(),
				&self.repository.tree(),
			),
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
		let base_project = BaseProject::new(&found, view, project);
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
			path_set_map: base_project.path_set_map,
			tree: found.listing.tree,
		});
		judged
	}

	fn moved(&self, target: &TargetTree, has_failed: bool) -> Option<TargetTree> {
		let has_waited = self.dev_shell.take_has_built();
		if target.tree_id.is_some() || !(has_failed || has_waited) {
			return None;
		}
		TargetTree::read(
			self.place,
			&self.request.target,
			&self.repository.draft(),
			&self.listing_source,
		)
		.ok()
		.filter(|fresh| fresh.listing != target.listing)
	}

	pub(crate) fn opening(&self) -> Result<Opening, OpenError> {
		if self.request.is_forced {
			self.listing_source.forget();
		}
		let ledger = self.repository.draft();
		ledger.sweep(&self.place.root, &|| {
			self.place
				.git
				.as_ref()
				.map_or_else(|| Some(Tree::default()), |git| git.index_tree(None).ok())
		});
		let mut target = TargetTree::read(
			self.place,
			&self.request.target,
			&ledger,
			&self.listing_source,
		)
		.map_err(|error| {
			unreadable_setting(self.place, &self.host.caller.directory, self.request)
				.unwrap_or(error)
		})?;
		for _ in 1..ATTEMPT_COUNT {
			let outcome = self.attempt(&target);
			let Some(fresh) = self.moved(&target, outcome.is_err()) else {
				return outcome;
			};
			target = fresh;
		}
		self.attempt(&target)
	}

	fn pinned(&self, shell: &ShellState, file: &SettingFile) -> Option<PinnedOpening> {
		let running = self.host.running.as_ref()?;
		let ShellState::Ready(env) = shell else {
			return None;
		};
		if is_pinned_already(self.host.caller) {
			return None;
		}
		Some(PinnedOpening {
			named_by_variable: (file.origin == SettingOrigin::Variable)
				.then(|| self.place.root.join(&file.path)),
			program: pinned_program(running, &env.path_list)?,
		})
	}

	fn source<'view>(
		&'view self,
		view: View<'view>,
		staged: Option<&'view WorktreeListing>,
	) -> Result<SettingSource<'view>, OpenError> {
		let choice = SettingChoice {
			directory: &self.host.caller.directory,
			request: self.request,
			view,
		};
		SettingSource::of(&choice, staged)
	}

	fn workspace(
		&self,
		target: &TargetTree,
		used: UsedSetting,
		shell: ShellState,
		judged: Judged,
	) -> Workspace {
		let project = used.project;
		let warning_list = project
			.warning_list
			.iter()
			.cloned()
			.chain(used.warning_list)
			.chain(target_warning_list(target, &project.shell))
			.chain(judged.warning)
			.collect();
		Workspace {
			base: judged.base,
			cache: self.host.cache.clone(),
			git: self.place.git.clone(),
			head: target.head,
			is_default_branch: judged.is_default_branch,
			listing: target.listing.clone(),
			listing_source: self.listing_source.clone(),
			project,
			repository: self.repository.clone(),
			root: self.place.root.clone(),
			setting: used.file,
			shell,
			shell_changed: judged.shell_changed,
			target: self.request.target.clone(),
			tree_id: target.tree_id,
			warning_list,
		}
	}
}

fn is_pinned_already(caller: &Caller) -> bool {
	caller
		.variable(PINNED_VARIABLE)
		.is_some_and(|value| !value.is_empty())
}
