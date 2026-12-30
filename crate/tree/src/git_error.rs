use std::error::Error;
use std::ffi::OsStr;
use std::fmt;
use std::io::{self, ErrorKind};
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{Call, Captured};

use crate::GitErrorKind;
use crate::git_env::CONFIG_OPTION;
use crate::git_version::{GitVersion, OLDEST_GIT};

const OWNER_ADVICE: &str = "git config --global --add safe.directory ";
const PLACE_PREFIX_LIST: [&str; 2] = ["--git-dir=", "--work-tree="];
const SIDE_NOTE_PREFIX_LIST: [&str; 2] = ["hint:", "warning:"];

#[derive(Clone, Debug)]
pub enum GitError {
	Failed {
		command: String,
		message: String,
	},
	File {
		path: PathBuf,
		source: Arc<io::Error>,
	},
	Missing,
	Output {
		command: String,
	},
	Owner {
		advice: String,
	},
	Spawn {
		command: String,
		source: Arc<io::Error>,
	},
	TooOld {
		version: GitVersion,
	},
	UnknownBase {
		name: String,
	},
	Unmerged {
		path: PathBuf,
	},
	WithoutWorktree {
		git_dir: PathBuf,
	},
}

#[derive(Debug)]
struct Account {
	help: Option<String>,
	kind: GitErrorKind,
	message: String,
}

impl Account {
	fn program(message: String) -> Self {
		Self {
			help: Some(format!("install git {OLDEST_GIT} or newer")),
			kind: GitErrorKind::Program,
			message,
		}
	}

	const fn repository(message: String) -> Self {
		Self {
			help: None,
			kind: GitErrorKind::Repository,
			message,
		}
	}
}

impl GitError {
	fn account(&self) -> Account {
		match self.clone() {
			Self::Failed { command, message } => {
				Account::repository(format!("`{command}` failed: {message}"))
			}
			Self::File { path, source } => {
				Account::repository(format!("`{path}`: {source}", path = printable(&path)))
			}
			Self::Missing => Account::program("git is not on the PATH".to_owned()),
			Self::Output { command } => {
				Account::repository(format!("`{command}` printed an unexpected answer"))
			}
			Self::Owner { advice } => Account {
				help: Some(advice),
				..Account::repository(
					"git refuses this repository: it belongs to another user".to_owned(),
				)
			},
			Self::Spawn { command, source } => {
				Account::repository(format!("cannot run `{command}`: {source}"))
			}
			Self::TooOld { version } => Account::program(format!("git {version} is too old")),
			Self::UnknownBase { name } => Account::repository(format!(
				"base `{name}` is not a commit",
				name = printable(&name)
			)),
			Self::Unmerged { path } => Account {
				help: Some("resolve the conflict, then git add".to_owned()),
				kind: GitErrorKind::Usage,
				message: format!("`{path}` is not merged", path = printable(&path)),
			},
			Self::WithoutWorktree { git_dir } => Account::repository(format!(
				"`{path}` has no worktree",
				path = printable(&git_dir)
			)),
		}
	}

	pub(crate) fn at<Output>(
		path: &Path,
		work: impl FnOnce(&Path) -> io::Result<Output>,
	) -> Result<Output, Self> {
		work(path).map_err(|source| Self::file(path, source))
	}

	pub(crate) fn failed(call: &Call, captured: &Captured) -> Self {
		owner_advice(captured).map_or_else(
			|| Self::Failed {
				command: command_text(call),
				message: failure_message(captured),
			},
			|advice| Self::Owner { advice },
		)
	}

	pub(crate) fn file(path: &Path, source: io::Error) -> Self {
		Self::File {
			path: path.to_path_buf(),
			source: Arc::new(source),
		}
	}

	#[must_use]
	pub fn help(&self) -> Option<String> {
		self.account().help
	}

	#[must_use]
	pub fn kind(&self) -> GitErrorKind {
		self.account().kind
	}

	pub(crate) fn output(call: &Call) -> Self {
		Self::Output {
			command: command_text(call),
		}
	}

	pub(crate) fn refused(call: &Call, message: &str) -> Self {
		Self::Failed {
			command: command_text(call),
			message: message.to_owned(),
		}
	}

	pub(crate) fn spawn(call: &Call, source: io::Error) -> Self {
		if source.kind() == ErrorKind::NotFound && call.directory().is_dir() {
			return Self::Missing;
		}
		Self::Spawn {
			command: command_text(call),
			source: Arc::new(source),
		}
	}
}

impl fmt::Display for GitError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(&self.account().message)
	}
}

impl Error for GitError {}

fn command_text(call: &Call) -> String {
	let mut is_after_option = false;
	call.argv()
		.into_iter()
		.map(printable)
		.filter(|word| {
			let is_option = word == CONFIG_OPTION;
			let is_value = mem::replace(&mut is_after_option, is_option);
			let is_place = PLACE_PREFIX_LIST
				.iter()
				.any(|prefix| word.starts_with(prefix));
			!(is_option || is_value || is_place)
		})
		.collect::<Vec<_>>()
		.join(" ")
}

fn exit_text(code: Option<i32>) -> String {
	code.map_or_else(
		|| "killed by a signal".to_owned(),
		|number| format!("exit code {number}"),
	)
}

fn failure_message(captured: &Captured) -> String {
	let text = captured.error_text();
	let is_reason = |line: &&str| {
		!SIDE_NOTE_PREFIX_LIST
			.iter()
			.any(|prefix| line.starts_with(prefix))
	};
	text.lines()
		.find(is_reason)
		.or_else(|| text.lines().next())
		.map_or_else(
			|| exit_text(captured.code),
			|line| line.trim_end_matches('.').to_owned(),
		)
}

fn owner_advice(captured: &Captured) -> Option<String> {
	captured
		.error_text()
		.lines()
		.map(str::trim)
		.find(|line| line.starts_with(OWNER_ADVICE))
		.map(str::to_owned)
}

pub(crate) fn printable<T>(text: T) -> String
where
	T: AsRef<OsStr>,
{
	text.as_ref()
		.to_string_lossy()
		.chars()
		.fold(String::new(), |mut printed, character| {
			if character.is_control() {
				printed.extend(character.escape_default());
			} else {
				printed.push(character);
			}
			printed
		})
}
