use std::ffi::OsStr;
use std::path::Path;

use environment::judges_pushed_ref;
use policy::Policy;
use setting::Kind;
use verdict::OutsideInput;
use workspace::{BaseDefinition, Workspace};

use crate::Scope;
use crate::basis::Basis;
use crate::check_survey::CheckSurvey;
use crate::identity::Identity;
use crate::survey::SurveyedFile;

const ATTRIBUTE_FILE: &str = ".gitattributes";
const SHELL_LOCK: &str = "flake.lock";

#[derive(Clone, Copy, Debug)]
pub(crate) struct CheckScope<'plan> {
	pub basis: &'plan Basis,
	pub has_lost_outside: bool,
	pub identity: &'plan Identity<'plan>,
	pub is_narrowed: bool,
	pub outside: &'plan OutsideInput,
	pub scope: &'plan Scope,
	pub survey: &'plan CheckSurvey<'plan>,
	pub workspace: &'plan Workspace,
}

impl CheckScope<'_> {
	fn changed_entry(&self) -> bool {
		self.scope.touched_set.iter().any(|path| {
			self.identity.enters(path)
				|| (self.identity.lists(path) && self.is_added_or_removed(path))
		})
	}

	fn is_added_or_removed(&self, path: &Path) -> bool {
		let is_present = self.workspace.listing.tree.contains(path);
		self.workspace
			.base
			.as_ref()
			.map_or(!self.is_narrowed, |base| {
				base.tree.contains(path) != is_present
			})
	}

	fn is_defined_as_before(&self) -> bool {
		let check = self.survey.check;
		self.workspace
			.base
			.as_ref()
			.is_some_and(|base| match &base.definition {
				BaseDefinition::Changed(definition_map) => {
					definition_map.get(&check.name) == Some(&check.definition())
				}
				BaseDefinition::Same => true,
				BaseDefinition::Unknown => false,
			})
	}

	fn is_ending_moved(&self) -> bool {
		matches!(
			self.survey.check.kind,
			Kind::Policy(Policy::LineEnding { ending: _ending })
		) && self
			.scope
			.touched_set
			.iter()
			.any(|path| path.file_name() == Some(OsStr::new(ATTRIBUTE_FILE)))
	}

	fn is_link_moved(&self, position: usize) -> bool {
		matches!(self.survey.check.kind, Kind::Policy(Policy::Link))
			&& self.survey.link.path_list(position).iter().any(|followed| {
				self.scope
					.touched_set
					.iter()
					.any(|path| path.starts_with(followed))
			})
	}

	fn is_newly_chosen(&self, path: &Path) -> bool {
		!self.is_narrowed
			&& self
				.workspace
				.base
				.as_ref()
				.and_then(|base| base.path_set_map.get(&self.survey.check.name))
				.is_some_and(|path_set| !path_set.contains(path))
	}

	fn is_shell_changed(&self) -> bool {
		if matches!(self.survey.check.kind, Kind::Policy(_)) {
			self.workspace.project.shell.uses_nix()
				&& self.scope.touched_set.contains(Path::new(SHELL_LOCK))
		} else {
			self.workspace.shell_changed
		}
	}

	pub(crate) fn is_whole(&self) -> bool {
		self.scope.whole.is_some()
			|| self.changed_entry()
			|| self.is_ending_moved()
			|| judges_pushed_ref(self.survey.check, &self.workspace.caller)
			|| (!self.is_narrowed
				&& (self.has_lost_outside
					|| !self.outside.is_empty()
					|| !self.is_defined_as_before()
					|| self.is_shell_changed()))
	}

	fn touches(&self, is_read: impl Fn(&Path) -> bool) -> bool {
		self.scope
			.touched_set
			.iter()
			.any(|path| self.survey.reader_list(path).into_iter().any(&is_read))
	}

	pub(crate) fn touches_file(&self, position: usize, file: &SurveyedFile<'_>) -> bool {
		self.scope.touched_set.contains(file.path)
			|| self.is_newly_chosen(file.path)
			|| self.is_link_moved(position)
	}

	pub(crate) fn touches_folder(&self, folder: &Path) -> bool {
		self.touches(|path| self.survey.folder_reads(folder, path))
	}

	pub(crate) fn touches_project(&self) -> bool {
		self.touches(|_| true)
	}
}
