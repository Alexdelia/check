use std::time::Duration;

use setting::Stage;
use tree::Git;
use ui::{Fragment, resource};
use workspace::{BaseRule, SettingOrigin, Target};

use crate::RunRequest;
use crate::opened::Opened;

pub(crate) const CONFIG_OPTION: &str = "--config";

const FULL: &str = "--full";
const ID_LENGTH: usize = 40;
const PROGRAM: &str = "check";
const SHORT_ID_LENGTH: usize = 12;

#[derive(Clone, Copy, Debug)]
pub(crate) struct RunHint<'run> {
	pub opened: &'run Opened,
	pub request: &'run RunRequest,
}

impl RunHint<'_> {
	fn base(&self) -> Vec<String> {
		let base = match &self.request.open.base {
			BaseRule::Configured | BaseRule::Head => return Vec::new(),
			BaseRule::Remote => self.found_base(),
			BaseRule::Revision(name) => Some(name.clone()),
		};
		base.map_or_else(|| vec![FULL.to_owned()], |name| option("--base", &name))
	}

	fn config(&self) -> Vec<String> {
		self.request
			.open
			.setting
			.typed
			.as_ref()
			.filter(|_| self.opened.workspace.setting.origin == SettingOrigin::Typed)
			.map_or_else(Vec::new, |path| {
				option(CONFIG_OPTION, &path.display().to_string())
			})
	}

	fn file(&self) -> Vec<String> {
		self.request
			.typed
			.file_list
			.iter()
			.flat_map(|path| option("--file", path))
			.collect()
	}

	pub(crate) fn fix(&self) -> Option<Vec<String>> {
		let selection = match &self.request.open.target {
			Target::Commit(_) if !self.is_head() => return None,
			Target::Message(_) => return None,
			Target::Commit(_) | Target::Index(_) => self.worktree_selection(),
			Target::Worktree => self.selection(),
		};
		Some(command(&[
			self.config(),
			selection,
			self.stage(),
			vec!["--fix".to_owned()],
		]))
	}

	pub(crate) fn force(&self, name: &str) -> Vec<String> {
		command(&[
			self.config(),
			self.target(),
			self.selection(),
			self.stage(),
			option("--force", name),
		])
	}

	fn found_base(&self) -> Option<String> {
		self.opened
			.workspace
			.base
			.as_ref()
			.map(|base| base.name.clone())
	}

	pub(crate) fn full(&self) -> Vec<String> {
		command(&[
			self.config(),
			self.target(),
			self.stage(),
			vec![FULL.to_owned()],
		])
	}

	fn is_head(&self) -> bool {
		let workspace = &self.opened.workspace;
		let head = workspace
			.git
			.as_ref()
			.and_then(|git| Git::head(git).ok().flatten());
		head.is_some() && head == workspace.head
	}

	pub(crate) fn manual_list(&self) -> Vec<&str> {
		let option = &self.request.option;
		if !option.full || !option.name_list.is_empty() || self.request.typed.has_stage {
			return Vec::new();
		}
		self.opened
			.workspace
			.project
			.check_list
			.iter()
			.filter(|check| check.stage == Stage::Manual)
			.map(|check| check.name.as_str())
			.collect()
	}

	pub(crate) fn only(&self, name: &str) -> Vec<String> {
		self.same(&[name.to_owned()])
	}

	fn same(&self, rest: &[String]) -> Vec<String> {
		command(&[
			self.config(),
			self.target(),
			self.selection(),
			self.stage(),
			rest.to_vec(),
		])
	}

	fn selection(&self) -> Vec<String> {
		if self.request.option.full {
			return vec![FULL.to_owned()];
		}
		[self.base(), self.file()].concat()
	}

	fn stage(&self) -> Vec<String> {
		if !self.request.typed.has_stage {
			return Vec::new();
		}
		match self.request.option.stage {
			Stage::Commit => option("--stage", "commit"),
			Stage::Manual => option("--stage", "manual"),
			Stage::Message => Vec::new(),
			Stage::Push => option("--stage", "push"),
		}
	}

	fn target(&self) -> Vec<String> {
		match &self.request.open.target {
			Target::Commit(revision) => option("--commit", shortened(revision)),
			Target::Index(_) => vec!["--staged".to_owned()],
			Target::Message(_) | Target::Worktree => Vec::new(),
		}
	}

	pub(crate) fn within(&self, limit: Duration) -> Vec<String> {
		let limit_list = option("--within", &word_of(limit));
		self.same(&[limit_list, self.request.option.name_list.clone()].concat())
	}

	fn worktree_selection(&self) -> Vec<String> {
		let file = self.file();
		if !file.is_empty() {
			return file;
		}
		self.found_base()
			.filter(|_| self.opened.scope.whole.is_none())
			.map_or_else(|| vec![FULL.to_owned()], |name| option("--base", &name))
	}
}

fn command(part_list: &[Vec<String>]) -> Vec<String> {
	[&[vec![PROGRAM.to_owned()]], part_list].concat().concat()
}

pub(crate) fn hinted(word_list: &[String]) -> Fragment {
	let argv: Vec<&str> = word_list.iter().map(String::as_str).collect();
	resource::hinted_command(&argv)
}

fn option(name: &str, value: &str) -> Vec<String> {
	vec![name.to_owned(), value.to_owned()]
}

pub(crate) fn shortened(revision: &str) -> &str {
	let is_id =
		revision.len() >= ID_LENGTH && revision.bytes().all(|byte| byte.is_ascii_hexdigit());
	revision
		.get(..SHORT_ID_LENGTH)
		.filter(|_| is_id)
		.unwrap_or(revision)
}

fn word_of(duration: Duration) -> String {
	match duration.subsec_millis() {
		0 => format!("{second}s", second = duration.as_secs()),
		_ => format!("{milli}ms", milli = duration.as_millis()),
	}
}
