use std::fs;
use std::path::Path;

use setting::FILE_NAME;

use crate::install_help::install_help;
use crate::open_error::OpenErrorKind;
use crate::other_worktree::path_in_other_worktree;
use crate::own_path::{own_path, without_parent};
use crate::project_reader::setting_text;
use crate::setting_history::SettingHistory;
use crate::shown_word::shown_word;
use crate::{OpenError, OpenRequest, SettingFile, SettingOrigin, Target, View};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ChosenSetting {
	pub file: SettingFile,
	pub warning: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SettingChoice<'choice> {
	pub directory: &'choice Path,
	pub request: &'choice OpenRequest,
	pub view: View<'choice>,
}

impl SettingChoice<'_> {
	pub(crate) fn chosen(&self) -> Result<ChosenSetting, OpenError> {
		let asked = &self.request.setting;
		let file = match (&asked.typed, &asked.variable) {
			(Some(typed), _) if asked.is_hook => return self.known_to_the_hook(typed),
			(Some(typed), _) => self.given(SettingOrigin::Typed, self.directory, typed)?,
			(None, Some(variable)) if asked.is_hook => self.without_a_known_path(variable)?,
			(None, Some(variable)) => self.named_by_variable(variable)?,
			(None, None) => SettingFile::default(),
		};
		Ok(ChosenSetting {
			file,
			warning: None,
		})
	}

	fn given(
		&self,
		origin: SettingOrigin,
		folder: &Path,
		given: &Path,
	) -> Result<SettingFile, OpenError> {
		let whole = folder.join(given);
		let own = own_path(self.view.worktree, &whole).filter(|path| !path.as_os_str().is_empty());
		let is_named_from_outside = given.is_absolute() || own.is_none();
		let other = self
			.view
			.git
			.filter(|_| is_named_from_outside)
			.and_then(|git| path_in_other_worktree(git, self.view.worktree, &whole));
		if let Some(relative) = other {
			return Err(OpenError::usage(&format!(
				"{given} lies in another worktree of this repository",
				given = given.display()
			))
			.with_help(&format!(
				"give it relative to the root: {relative}",
				relative = shown_word(&relative)
			)));
		}
		Ok(SettingFile {
			origin,
			path: own.unwrap_or_else(|| without_parent(whole)),
		})
	}

	fn has_root_file(&self) -> bool {
		let file = Path::new(FILE_NAME);
		self.view.listing.tree.contains(file) || self.is_on_disk(file)
	}

	fn is_on_disk(&self, path: &Path) -> bool {
		fs::symlink_metadata(self.view.worktree.join(path)).is_ok()
	}

	fn is_removed_beside_the_root_file(&self, path: &Path) -> bool {
		SettingHistory {
			git: self.view.git,
			request: self.request,
		}
		.held_together(path, Path::new(FILE_NAME))
	}

	fn is_there(&self, path: &Path) -> bool {
		let is_commit = matches!(self.request.target, Target::Commit(_));
		self.view.listing.tree.contains(path)
			|| (!is_commit && self.is_on_disk(path))
			|| self.view.listing.tree.submodule_around(path).is_some()
			|| !matches!(setting_text(&self.view, path), Ok(None))
	}

	fn known_to_the_hook(&self, typed: &Path) -> Result<ChosenSetting, OpenError> {
		let file = self.given(SettingOrigin::Typed, self.view.worktree, typed)?;
		let is_replaced = file.path.is_relative()
			&& self.has_root_file()
			&& !self.is_there(&file.path)
			&& !self.is_removed_beside_the_root_file(&file.path);
		if !is_replaced {
			return Ok(ChosenSetting {
				file,
				warning: None,
			});
		}
		Ok(ChosenSetting {
			file: SettingFile::default(),
			warning: Some(format!(
				"the git hooks name {gone}, which is not here, {FILE_NAME} is used: check hook install --config {FILE_NAME}",
				gone = file.path.display()
			)),
		})
	}

	fn named_by_variable(&self, variable: &Path) -> Result<SettingFile, OpenError> {
		let root = self.view.worktree;
		if !self.has_root_file() {
			return self.given(SettingOrigin::Variable, root, variable);
		}
		if own_path(root, &root.join(variable)).as_deref() == Some(Path::new(FILE_NAME)) {
			return Ok(SettingFile::default());
		}
		Err(OpenError::usage(&format!(
			"2 settings: {FILE_NAME} and CHECK_CONFIG={variable}",
			variable = variable.display()
		))
		.with_help(&format!(
			"say which one: --config {FILE_NAME}, or unset CHECK_CONFIG"
		)))
	}

	fn without_a_known_path(&self, variable: &Path) -> Result<SettingFile, OpenError> {
		if self.has_root_file() {
			return Ok(SettingFile::default());
		}
		Err(OpenError::new(
			OpenErrorKind::Setting,
			format!("no {FILE_NAME}, and the git hooks do not read CHECK_CONFIG"),
		)
		.with_help(&install_help(variable)))
	}
}
