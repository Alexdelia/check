use capture::both;
use setting::{NixSetting, Project, ShellSetting, lenient_shell};
use tree::{Tree, WorktreeListing};

use crate::absent_setting::AbsentSetting;
use crate::base_project::BaseProject;
use crate::base_reading::{BaseReading, base_view};
use crate::dev_shell::DevShell;
use crate::edited_definition::edited_definition_warning;
use crate::given_setting::GivenSetting;
use crate::idle_shell::idle_shell_warning;
use crate::nested_setting::nested_warning;
use crate::pinned_opening::pinned_opening;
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
	RepositoryFolder, SettingFile, ShellState, View, Workspace,
};

const ATTEMPT_COUNT: usize = 3;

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
		let shell = lenient_shell(&file.path, &|path| setting_text(view, path));
		GivenSetting::verify_flake(view, &shell)?;
		Ok(shell)
	}

	fn attempt(&self, target: &TargetTree) -> Result<Opening, OpenError> {
		let judged_view = View::of(self.place, &target.listing, target.judged.is_none());
		let staged = staged_beside_message(judged_view.git, self.host.caller, &self.request.target);
		let SettingSource { chosen, view } = self.source(judged_view, staged.as_ref())?;
		let asked = self.asked_shell(&view, &chosen.file)?;
		let judged_tree = target.judged.as_ref();
		let mut shell = self.dev_shell.state(&judged_view, judged_tree, &asked)?;
		if let Some(pinned) = self.pinned(&shell, &chosen.file) {
			return Ok(Opening::Pinned(pinned));
		}
		let nix_setting =
			GivenSetting::of_target(&shell, &asked, self.host.store, &self.repository.shell())?;
		let reader = ProjectReader {
			file: &chosen.file.path,
			shared: SharedContent::new(self.repository.scan()),
		};
		let (loaded, guess) = both(
			|| reader.project(&view, nix_setting.as_ref()),
			|| self.guess(target, &view, &reader, nix_setting.as_ref()),
		);
		let project = loaded?;
		if project.shell != asked {
			shell = self
				.dev_shell
				.state(&judged_view, judged_tree, &project.shell)?;
			if let Some(pinned) = self.pinned(&shell, &chosen.file) {
				return Ok(Opening::Pinned(pinned));
			}
		}
		GivenSetting::verify_asked(&shell, &project.shell)?;
		let reading = if guess.configured == project.base {
			guess.reading
		} else {
			self.base_reading(target, &view, &reader, project.base.as_deref())
		}?;
		let judged = self.judged(&judged_view, &project, &shell, reading);
		let edited = edited_definition_warning(&judged_view, &project.shell);
		keep_used_setting(self.repository, self.place, self.request, &chosen.file);
		let mut used = UsedSetting::new(&view, project, chosen);
		used.warning_list.extend(edited);
		Ok(Opening::Ready(Box::new(
			self.workspace(target, used, shell, judged),
		)))
	}

	fn base_reading(
		&self,
		target: &TargetTree,
		view: &View<'_>,
		reader: &ProjectReader<'_>,
		configured: Option<&str>,
	) -> Result<BaseReading, OpenError> {
		BaseReading::new(
			self.request,
			target,
			view,
			reader,
			configured,
			&self.repository.tree(),
			&|base| GivenSetting::of_base(&self.dev_shell, base, reader.file),
		)
	}

	fn guess(
		&self,
		target: &TargetTree,
		view: &View<'_>,
		reader: &ProjectReader<'_>,
		nix_setting: Option<&NixSetting>,
	) -> Guess {
		let configured = reader.configured_base(view, nix_setting);
		Guess {
			reading: self.base_reading(target, view, reader, configured.as_deref()),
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
		if target.judged.is_some() || !(has_failed || has_waited) {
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
		pinned_opening(self.host, &self.place.root, shell, file)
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
			.chain(idle_shell_warning(&shell, &project.shell, self.host.caller))
			.chain(judged.warning)
			.collect();
		Workspace {
			base: judged.base,
			cache: self.host.cache.clone(),
			caller: self.host.caller.clone(),
			git: self.place.git.clone(),
			head: target.head,
			is_default_branch: judged.is_default_branch,
			is_strict: self.dev_shell.is_strict(),
			listing: target.listing.clone(),
			listing_source: self.listing_source.clone(),
			project,
			repository: self.repository.clone(),
			root: self.place.root.clone(),
			setting: used.file,
			shell,
			shell_changed: judged.shell_changed,
			target: self.request.target.clone(),
			tree_id: target.judged.map(|judged| judged.id),
			warning_list,
		}
	}
}
