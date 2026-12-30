use std::fs;
use std::path::{Path, PathBuf};

use crate::absent_file::absent_in_submodule;
use crate::followed_link::link_target;
use crate::ignore_rule::is_ignored_by_name;
use crate::install_help::install_help;
use crate::nested_setting::nested_list;
use crate::project_reader::setting_text;
use crate::removed_setting::RemovedSetting;
use crate::shown_word::shown_word;
use crate::{OpenError, OpenRequest, SettingFile, SettingOrigin, Target, View};
use setting::FILE_NAME;

#[derive(Clone, Debug)]
pub(crate) struct AbsentSetting<'absent> {
	pub file: &'absent SettingFile,
	pub remembered: Option<PathBuf>,
	pub request: &'absent OpenRequest,
	pub view: View<'absent>,
}

impl AbsentSetting<'_> {
	fn behind_a_link(&self) -> Option<OpenError> {
		let tracked = link_target(&self.view, &self.file.path).ok().flatten();
		let target = tracked
			.clone()
			.or_else(|| fs::read_link(self.whole()).ok())?;
		let end = tracked
			.as_ref()
			.map_or_else(|| self.whole(), |path| self.view.worktree.join(path));
		if !end.exists() {
			return Some(self.link_error(
				&target,
				"does not exist",
				"link it again, or enter the dev shell that does",
			));
		}
		(tracked.is_some() && end.is_file()).then(|| {
			self.link_error(
				&target,
				&format!("is not in {judged}", judged = self.judged()),
				&format!("git add {word}", word = shown_word(&target)),
			)
		})
	}

	pub(crate) fn error(&self) -> OpenError {
		let removed = RemovedSetting { absent: self };
		self.behind_a_link()
			.or_else(|| self.not_a_file())
			.or_else(|| self.not_in_what_is_judged())
			.or_else(|| removed.now())
			.or_else(|| self.ignored())
			.or_else(|| removed.earlier())
			.or_else(|| self.nested())
			.or_else(|| self.used_by_hand())
			.unwrap_or_else(|| self.nowhere())
	}

	fn ignored(&self) -> Option<OpenError> {
		let path = &self.file.path;
		let is_meant = match self.file.origin {
			SettingOrigin::Root => is_ignored_by_name(&self.view, path),
			SettingOrigin::Typed if self.is_hook() && path.is_relative() => {
				self.view.git.is_some() && self.view.is_ignored(path).unwrap_or(false)
			}
			SettingOrigin::Typed | SettingOrigin::Variable => false,
		};
		is_meant.then(|| {
			OpenError::setting(
				format!(
					"{name} is ignored by git and is not here",
					name = path.display()
				),
				"write it again, or enter the dev shell that writes it",
			)
		})
	}

	pub(crate) const fn is_hook(&self) -> bool {
		self.request.setting.is_hook
	}

	fn is_last_commit(&self, revision: &str) -> bool {
		self.view
			.git
			.and_then(|git| Some((git.commit(revision).ok()??, git.head().ok()??)))
			.is_some_and(|(commit, head)| commit == head)
	}

	pub(crate) fn is_named_by_the_hook(&self) -> bool {
		self.is_hook() && self.file.origin == SettingOrigin::Typed
	}

	const fn judged(&self) -> &'static str {
		match self.request.target {
			Target::Commit(_) => "the commit",
			Target::Index(_) => "the index",
			Target::Message(_) | Target::Worktree => "the worktree",
		}
	}

	fn link_error(&self, target: &Path, state: &str, help: &str) -> OpenError {
		OpenError::setting(
			format!(
				"{name} links to {target}, which {state}",
				name = self.file.path.display(),
				target = target.display()
			),
			help,
		)
	}

	pub(crate) fn moved(&self) -> Option<&Path> {
		nested_list(&self.view)
			.into_iter()
			.find(|path| *path != self.file.path)
	}

	fn nested(&self) -> Option<OpenError> {
		let is_named = self.is_named_by_the_hook();
		let found = self
			.moved()
			.filter(|_| is_named || self.file.origin == SettingOrigin::Root)?;
		let shown = found.display();
		let command = self.with_config(found);
		Some(if is_named {
			OpenError::setting(
				format!(
					"no {path}, {shown} is not read",
					path = self.file.path.display()
				),
				&command,
			)
		} else {
			OpenError::setting(
				format!("no {FILE_NAME} at the root, {shown} is not read"),
				&format!("{command}, or a {FILE_NAME} with extend = [\"{shown}\"]"),
			)
		})
	}

	fn not_a_file(&self) -> Option<OpenError> {
		let whole = self.whole();
		fs::metadata(&whole)
			.is_ok_and(|metadata| !metadata.is_file())
			.then(|| {
				let inner = self.file.path.join(FILE_NAME);
				let message = format!("{name} is not a file", name = self.file.path.display());
				if whole.join(FILE_NAME).is_file() {
					OpenError::setting(message, &self.with_config(&inner))
				} else {
					OpenError::setting(message, "give the path of a file")
				}
			})
	}

	fn not_in_what_is_judged(&self) -> Option<OpenError> {
		let path = &self.file.path;
		if let Some(absent) = absent_in_submodule(&self.view, path) {
			return Some(OpenError::setting(absent.message, &absent.help));
		}
		if !self.whole().is_file() {
			return None;
		}
		let shown = path.display();
		let word = shown_word(path);
		match &self.request.target {
			Target::Index(_) => Some(OpenError::setting(
				format!("{shown} is not in the index"),
				&format!("git add {word}, or keep it private: a line in .git/info/exclude"),
			)),
			Target::Commit(revision) if !self.is_hook() => Some(OpenError::setting(
				format!("{shown} is not in commit {revision}"),
				"a commit is judged with the setting it holds, or with one outside of the repository: --config PATH",
			)),
			Target::Commit(revision) if self.is_last_commit(revision) => Some(OpenError::setting(
				format!("{shown} is not in the commit"),
				&format!("git add {word}, then commit it"),
			)),
			Target::Commit(_) | Target::Message(_) | Target::Worktree => None,
		}
	}

	fn nowhere(&self) -> OpenError {
		let path = &self.file.path;
		let shown = path.display();
		let written = format!("check init --config {word}", word = shown_word(path));
		match self.file.origin {
			SettingOrigin::Typed if self.is_hook() && path.is_absolute() => OpenError::setting(
				format!("the git hooks read {shown}, which does not exist"),
				"check hook install --config PATH",
			),
			SettingOrigin::Typed if !self.is_hook() => {
				OpenError::setting(format!("{shown} does not exist"), &written)
			}
			SettingOrigin::Variable => OpenError::setting(
				format!("CHECK_CONFIG names {shown}, which does not exist"),
				&written,
			),
			SettingOrigin::Root | SettingOrigin::Typed => {
				let place = match &self.request.target {
					Target::Commit(revision) => format!("commit {revision}"),
					Target::Index(_) | Target::Message(_) | Target::Worktree => {
						self.view.worktree.display().to_string()
					}
				};
				OpenError::missing(path, &place)
			}
		}
	}

	fn used_by_hand(&self) -> Option<OpenError> {
		let used = self.remembered.as_ref().filter(|path| {
			self.is_hook()
				&& self.file.origin == SettingOrigin::Root
				&& !matches!(setting_text(&self.view, path), Ok(None))
		})?;
		Some(OpenError::setting(
			format!(
				"no {FILE_NAME}, runs by hand read {used}",
				used = used.display()
			),
			&install_help(used),
		))
	}

	fn whole(&self) -> PathBuf {
		self.view.worktree.join(&self.file.path)
	}

	pub(crate) fn with_config(&self, path: &Path) -> String {
		let command = if self.is_hook() {
			"check hook install"
		} else {
			"check"
		};
		format!("{command} --config {word}", word = shown_word(path))
	}
}
