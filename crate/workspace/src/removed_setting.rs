use std::path::Path;

use setting::FILE_NAME;

use crate::absent_setting::AbsentSetting;
use crate::setting_history::SettingHistory;
use crate::shown_word::shown_word;
use crate::{OpenError, Target};

const SHORT_ID_LENGTH: usize = 12;
const UNINSTALL_HELP: &str = "or stop using check here: check hook uninstall";

#[derive(Clone, Copy, Debug)]
pub(crate) struct RemovedSetting<'removed> {
	pub absent: &'removed AbsentSetting<'removed>,
}

impl<'removed> RemovedSetting<'removed> {
	pub(crate) fn earlier(self) -> Option<OpenError> {
		let path = &self.absent.file.path;
		if !self.absent.is_named_by_the_hook() || path.is_absolute() {
			return None;
		}
		let commit = self.history().removal(path)?.commit.to_string();
		let short = commit.get(..SHORT_ID_LENGTH).unwrap_or(&commit);
		let message = format!(
			"commit {short} removed {path}, {loss}",
			loss = self.loss(),
			path = path.display()
		);
		let help = self
			.other_file()
			.unwrap_or_else(|| format!("check hook install --config PATH, {UNINSTALL_HELP}"));
		Some(OpenError::setting(message, &help))
	}

	fn has_root_file(self) -> bool {
		self.absent.is_named_by_the_hook()
			&& self.absent.view.listing.tree.contains(Path::new(FILE_NAME))
	}

	fn help(self) -> String {
		if let Some(other) = self.other_file() {
			return other;
		}
		let kept = self.restored();
		if self.absent.is_hook() {
			format!("{kept}, {UNINSTALL_HELP}")
		} else {
			kept
		}
	}

	const fn history(self) -> SettingHistory<'removed> {
		SettingHistory {
			git: self.absent.view.git,
			request: self.absent.request,
		}
	}

	fn loss(self) -> &'static str {
		if self.has_root_file() {
			"the git hooks read it"
		} else {
			"nothing would be judged"
		}
	}

	pub(crate) fn now(self) -> Option<OpenError> {
		let path = &self.absent.file.path;
		if !self.history().before(path)?.contains(path) {
			return None;
		}
		let shown = path.display();
		let loss = self.loss();
		let message = match &self.absent.request.target {
			Target::Commit(_) => format!("these commits remove {shown}, {loss}"),
			Target::Index(_) => format!("this commit removes {shown}, {loss}"),
			Target::Message(_) | Target::Worktree => {
				format!("{shown} is in the last commit, not on the disk")
			}
		};
		Some(OpenError::setting(message, &self.help()))
	}

	fn other_file(self) -> Option<String> {
		if self.has_root_file() {
			return Some(format!(
				"to read {FILE_NAME} instead: {command}",
				command = self.absent.with_config(Path::new(FILE_NAME))
			));
		}
		self.absent
			.moved()
			.map(|moved| format!("moved? {command}", command = self.absent.with_config(moved)))
	}

	fn restored(self) -> String {
		let path = &self.absent.file.path;
		let word = shown_word(path);
		let is_staged = || {
			self.absent
				.view
				.git
				.and_then(|git| git.index_tree(None).ok())
				.is_some_and(|tree| tree.contains(path))
		};
		match &self.absent.request.target {
			Target::Commit(_) => "keep it".to_owned(),
			Target::Message(_) | Target::Worktree if is_staged() => format!("git restore {word}"),
			Target::Index(_) | Target::Message(_) | Target::Worktree => {
				format!("git restore --staged --worktree {word}")
			}
		}
	}
}
