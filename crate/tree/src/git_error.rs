use std::error::Error;
use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{Call, Captured};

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
	Output {
		command: String,
	},
	Spawn {
		command: String,
		source: Arc<io::Error>,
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

impl GitError {
	pub(crate) fn at<Output>(
		path: &Path,
		work: impl FnOnce(&Path) -> io::Result<Output>,
	) -> Result<Output, Self> {
		work(path).map_err(|source| Self::file(path, source))
	}

	pub(crate) fn failed(call: &Call, captured: &Captured) -> Self {
		Self::Failed {
			command: command_text(call),
			message: failure_message(captured),
		}
	}

	pub(crate) fn file(path: &Path, source: io::Error) -> Self {
		Self::File {
			path: path.to_path_buf(),
			source: Arc::new(source),
		}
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
		Self::Spawn {
			command: command_text(call),
			source: Arc::new(source),
		}
	}
}

impl fmt::Display for GitError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self.clone() {
			Self::Failed { command, message } => write!(f, "`{command}` failed: {message}"),
			Self::File { path, source } => {
				write!(f, "`{path}`: {source}", path = printable(&path))
			}
			Self::Output { command } => write!(f, "`{command}` printed an unexpected answer"),
			Self::Spawn { command, source } => write!(f, "cannot run `{command}`: {source}"),
			Self::UnknownBase { name } => {
				write!(f, "base `{name}` is not a commit", name = printable(&name))
			}
			Self::Unmerged { path } => {
				write!(f, "`{path}` is not merged", path = printable(&path))
			}
			Self::WithoutWorktree { git_dir } => {
				write!(f, "`{path}` has no worktree", path = printable(&git_dir))
			}
		}
	}
}

impl Error for GitError {}

fn command_text(call: &Call) -> String {
	call.argv()
		.into_iter()
		.map(printable)
		.filter(|argument| {
			!PLACE_PREFIX_LIST
				.iter()
				.any(|prefix| argument.starts_with(prefix))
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
