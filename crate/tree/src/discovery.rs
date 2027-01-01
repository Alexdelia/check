use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use capture::{Call, Capture, Captured};

use crate::git_call::captured;
use crate::git_env::{quiet, scrubbed};
use crate::record::split_once;
use crate::{Git, GitError, ObjectFormat};

const BARE_PATH_COUNT: usize = 2;
const NOT_FOUND_MESSAGE: &str = "fatal: not a git repository (or any ";
const QUESTION_LIST: [&str; 6] = [
	"rev-parse",
	"--show-object-format",
	"--is-inside-work-tree",
	"--git-common-dir",
	"--absolute-git-dir",
	"--show-toplevel",
];
const WORKTREE_PATH_COUNT: usize = 3;

fn answer<'capture>(
	capture: &'capture dyn Capture,
	call: &Call,
) -> Result<Option<Git<'capture>>, GitError> {
	let captured = captured(capture, call)?;
	let is_outside = captured
		.error_text()
		.lines()
		.any(|line| line.starts_with(NOT_FOUND_MESSAGE));
	if !captured.passed() && is_outside {
		return Ok(None);
	}
	if !captured.passed() && !is_bare_answer(&captured) {
		return Err(GitError::failed(call, &captured));
	}
	parsed(capture, call.directory(), &captured)
		.map(Some)
		.ok_or_else(|| GitError::output(call))
}

pub(crate) fn from_directory<'capture>(
	capture: &'capture dyn Capture,
	directory: &Path,
) -> Result<Option<Git<'capture>>, GitError> {
	answer(capture, &scrubbed(question(directory)))
}

pub(crate) fn from_environment<'capture>(
	capture: &'capture dyn Capture,
	start: &Path,
) -> Result<Option<Git<'capture>>, GitError> {
	answer(capture, &quiet(question(start)))
}

fn is_bare_answer(captured: &Captured) -> bool {
	captured
		.stdout
		.split(|byte| *byte == b'\n')
		.nth(1)
		.is_some_and(|inside_worktree| inside_worktree == b"false")
}

fn parsed<'capture>(
	capture: &'capture dyn Capture,
	start: &Path,
	captured: &Captured,
) -> Option<Git<'capture>> {
	let output = captured.stdout.strip_suffix(b"\n")?;
	let (format_name, answer_list) = split_once(output, b'\n')?;
	let (_, path_text) = split_once(answer_list, b'\n')?;
	let path_count = if captured.passed() {
		WORKTREE_PATH_COUNT
	} else {
		BARE_PATH_COUNT
	};
	let mut path_list = Some(path_list(path_text))
		.filter(|path_list| path_list.len() == path_count)?
		.into_iter();
	let format = match format_name {
		b"sha1" => ObjectFormat::Sha1,
		b"sha256" => ObjectFormat::Sha256,
		_ => return None,
	};
	let common_dir = start.join(path_list.next()?);
	Some(Git::new(
		capture,
		format,
		path_list.next()?,
		fs::canonicalize(&common_dir).unwrap_or(common_dir),
		path_list.next(),
	))
}

fn path_list(text: &[u8]) -> Vec<PathBuf> {
	let mut path_list: Vec<Vec<u8>> = Vec::new();
	for line in text.split(|byte| *byte == b'\n') {
		match path_list.last_mut() {
			Some(unfinished) if !line.starts_with(b"/") => {
				unfinished.push(b'\n');
				unfinished.extend_from_slice(line);
			}
			_ => path_list.push(line.to_vec()),
		}
	}
	path_list
		.iter()
		.map(|path| PathBuf::from(OsStr::from_bytes(path)))
		.collect()
}

fn question(directory: &Path) -> Call {
	Call::new("git", directory).argument_list(QUESTION_LIST)
}
