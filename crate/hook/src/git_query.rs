use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::fs;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};

use capture::{Call, Capture, Captured};

use crate::HookError;
use crate::hooks_path_setting::HooksPathSetting;
use crate::shell_word::shown_shell_word;

const CONFIG_FILE_VARIABLE: &str = "GIT_CONFIG";
const REPOSITORY_VARIABLE_LIST: [&str; 4] =
	["GIT_COMMON_DIR", "GIT_DIR", "GIT_PREFIX", "GIT_WORK_TREE"];
const UNSET_SETTING: i32 = 1;
const WORKTREE_FIELD: &[u8] = b"worktree ";

pub(crate) struct GitQuery<'query> {
	capture: &'query dyn Capture,
	repository: RepositorySource,
	start: &'query Path,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RepositorySource {
	RunningHook,
	Start,
}

impl<'query> GitQuery<'query> {
	pub(crate) fn config_base(&self) -> PathBuf {
		self.worktree_root()
			.unwrap_or_else(|| self.start.to_path_buf())
	}

	pub(crate) fn default_hook_directory(&self) -> Result<PathBuf, HookError> {
		self.path(&["--git-common-dir"])
			.map(|directory| directory.join("hooks"))
	}

	pub(crate) fn hook_directory(&self) -> Result<PathBuf, HookError> {
		self.path(&["--git-path", "hooks"])
	}

	pub(crate) fn hooks_path_setting(&self) -> Result<Option<HooksPathSetting>, HookError> {
		self.setting(&["--show-scope", "--show-origin", "--type=path"])
			.map(|stdout| HooksPathSetting::parse(&stdout))
	}

	pub(crate) fn is_own_origin(&self, scope: &str, origin: &[u8]) -> Result<bool, HookError> {
		self.setting(&[scope, "--no-includes", "--show-origin"])
			.map(|stdout| stdout.split(|byte| *byte == 0).any(|field| field == origin))
	}

	pub(crate) fn new(
		capture: &'query dyn Capture,
		start: &'query Path,
		repository: RepositorySource,
	) -> Self {
		Self {
			capture,
			repository,
			start,
		}
	}

	fn passed(&self, captured: Captured) -> Result<Vec<u8>, HookError> {
		if captured.passed() {
			return Ok(captured.stdout);
		}
		let text = captured.error_text();
		let (first_line, other_line_list) = text.split_once('\n').unwrap_or((&text, ""));
		let cause = first_line
			.trim_start_matches("fatal: ")
			.trim_start_matches("error: ");
		Err(HookError::at(self.start, format!("git failed: {cause}")).with_help(other_line_list))
	}

	fn path(&self, argument_list: &[&str]) -> Result<PathBuf, HookError> {
		let captured = self.run(&[&["rev-parse"], argument_list].concat())?;
		let mut byte_list = self.passed(captured)?;
		if byte_list.last() == Some(&b'\n') {
			let _: Option<u8> = byte_list.pop();
		}
		if byte_list.is_empty() {
			return Err(HookError::at(
				self.start,
				format!(
					"git rev-parse {option} printed no path",
					option = argument_list.join(" ")
				),
			));
		}
		let path = self.start.join(OsString::from_vec(byte_list));
		Ok(settled(&path))
	}

	pub(crate) fn repository_option(&self) -> Result<String, HookError> {
		Ok(match self.repository {
			RepositorySource::RunningHook => format!(
				"--git-dir={directory}",
				directory = shown_shell_word(&self.path(&["--git-dir"])?)
			),
			RepositorySource::Start => {
				format!("-C {start}", start = shown_shell_word(self.start))
			}
		})
	}

	fn run(&self, argument_list: &[&str]) -> Result<Captured, HookError> {
		let call = Call::new("git", self.start)
			.argument_list(argument_list.iter().copied())
			.env("LC_ALL", "C")
			.env_remove(CONFIG_FILE_VARIABLE);
		let scoped = match self.repository {
			RepositorySource::RunningHook => call,
			RepositorySource::Start => REPOSITORY_VARIABLE_LIST
				.into_iter()
				.fold(call, Call::env_remove),
		};
		self.capture
			.run(&scoped)
			.map_err(|error| HookError::at(self.start, format!("cannot run git here: {error}")))
	}

	fn setting(&self, option_list: &[&str]) -> Result<Vec<u8>, HookError> {
		let captured = self.run(
			&[
				&["config", "--null"],
				option_list,
				&["--get-all", "core.hooksPath"],
			]
			.concat(),
		)?;
		if captured.code == Some(UNSET_SETTING) {
			return Ok(Vec::new());
		}
		self.passed(captured)
	}

	pub(crate) const fn start(&self) -> &Path {
		self.start
	}

	pub(crate) fn unset_hooks_path(&self, scope: &str) -> Result<(), HookError> {
		let captured = self.run(&["config", scope, "--unset-all", "core.hooksPath"])?;
		self.passed(captured).map(drop)
	}

	pub(crate) fn worktree_list(&self) -> Result<Vec<PathBuf>, HookError> {
		let captured = self.run(&["worktree", "list", "--porcelain"])?;
		Ok(self
			.passed(captured)?
			.split(|byte| *byte == b'\n')
			.filter_map(|line| line.strip_prefix(WORKTREE_FIELD))
			.map(|path| PathBuf::from(OsString::from_vec(path.to_vec())))
			.collect())
	}

	pub(crate) fn worktree_root(&self) -> Option<PathBuf> {
		self.path(&["--show-toplevel"]).ok()
	}
}

impl Debug for GitQuery<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("GitQuery")
			.field("repository", &self.repository)
			.field("start", &self.start)
			.finish_non_exhaustive()
	}
}

fn settled(path: &Path) -> PathBuf {
	path.ancestors()
		.find_map(|known| {
			let real = fs::canonicalize(known).ok()?;
			let rest = path.strip_prefix(known).ok()?;
			Some(real.join(rest).components().collect())
		})
		.unwrap_or_else(|| path.to_path_buf())
}
