use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use capture::{Call, Captured, both};

use crate::git_env::Config;
use crate::record::{path_of, record_list};
use crate::snapshot_store::snapshot_call;
use crate::tracked_file::{TrackedFile, tracked_file_list};
use crate::{Git, GitError, is_in_version_store};

const ATTEMPT_LIMIT: usize = 10;
const CHANGED_PREFIX: &[u8] = b"1 ";
const CHANGED_FIELD_COUNT: usize = 9;
const HEADER_PREFIX: &[u8] = b"# ";
const IGNORED_PREFIX: &[u8] = b"! ";
const INDEX_ARGUMENT_LIST: [&str; 5] = ["ls-files", "--stage", "-v", "-z", "--debug"];
const MATCHING_ARGUMENT_LIST: [&str; 8] = [
	"status",
	"--porcelain=v2",
	"-z",
	"--untracked-files=all",
	"--ignored=matching",
	"--ignore-submodules=all",
	"--no-renames",
	"--",
];
const STATUS_ARGUMENT_LIST: [&str; 7] = [
	"status",
	"--porcelain=v2",
	"-z",
	"--untracked-files=all",
	"--ignored=no",
	"--ignore-submodules=all",
	"--no-renames",
];
pub(crate) const STATUS_CONFIG_LIST: [Config; 3] = [
	("core.fileMode", "true"),
	("core.symlinks", "true"),
	("core.untrackedCache", "false"),
];
const UNCHANGED_IN_WORKTREE: u8 = b'.';
const UNMERGED_PREFIX: &[u8] = b"u ";
const UNMERGED_FIELD_COUNT: usize = 11;
const UNREADABLE_DIRECTORY: &str = "could not open directory";
const UNTRACKED_PREFIX: &[u8] = b"? ";
const WORKTREE_STATE_POSITION: usize = 3;

#[derive(Debug)]
pub(crate) struct Listing {
	index_call: Call,
	index_output: Vec<u8>,
	status_call: Call,
	status_output: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Status<'output> {
	Doubtful(&'output [u8]),
	Ignored(&'output [u8]),
	Nested,
	Settled,
	Untracked(&'output [u8]),
}

impl Listing {
	pub(crate) fn of(git: &Git<'_>, snapshot_index: Option<&Path>) -> Result<Self, GitError> {
		let call = |argument_list: &[&str], config_list: &[Config]| {
			snapshot_index.map_or_else(
				|| git.steady_call_with(argument_list, config_list),
				|index| snapshot_call(git, index, argument_list),
			)
		};
		let index_call = call(&INDEX_ARGUMENT_LIST, &[]);
		let status_call = call(&STATUS_ARGUMENT_LIST, &STATUS_CONFIG_LIST);
		let index_file =
			snapshot_index.map_or_else(|| git.git_dir().join("index"), Path::to_path_buf);
		for _ in 0..ATTEMPT_LIMIT {
			let stamp = index_stamp(&index_file);
			let (index, status) = both(|| git.passed(&index_call), || git.passed(&status_call));
			if index_stamp(&index_file) == stamp {
				return Ok(Self {
					status_output: complete(&status_call, status?)?.stdout,
					index_output: index?.stdout,
					index_call,
					status_call,
				});
			}
		}
		Err(GitError::refused(
			&status_call,
			&format!("the index changed during each of {ATTEMPT_LIMIT} attempts"),
		))
	}

	pub(crate) fn status_list(&self) -> Result<Vec<Status<'_>>, GitError> {
		record_list(&self.status_output)
			.map(status)
			.collect::<Option<_>>()
			.ok_or_else(|| GitError::output(&self.status_call))
	}

	pub(crate) fn tracked_list(&self) -> Result<Vec<TrackedFile<'_>>, GitError> {
		tracked_file_list(&self.index_output).ok_or_else(|| GitError::output(&self.index_call))
	}
}

pub(crate) fn complete(call: &Call, captured: Captured) -> Result<Captured, GitError> {
	let error_text = captured.error_text();
	error_text
		.lines()
		.find(|line| line.contains(UNREADABLE_DIRECTORY))
		.map_or(Ok(captured), |line| Err(GitError::refused(call, line)))
}

pub(crate) fn index_stamp(index_file: &Path) -> Option<(u64, u64, i64, i64)> {
	let metadata = fs::metadata(index_file).ok()?;
	Some((
		metadata.ino(),
		metadata.size(),
		metadata.mtime(),
		metadata.mtime_nsec(),
	))
}

pub(crate) fn matching_status_call(git: &Git<'_>, place_list: &[String]) -> Call {
	let argument_list: Vec<&str> = MATCHING_ARGUMENT_LIST
		.into_iter()
		.chain(place_list.iter().map(String::as_str))
		.collect();
	git.steady_call_with(&argument_list, &STATUS_CONFIG_LIST)
}

pub(crate) fn status(record: &[u8]) -> Option<Status<'_>> {
	let field = |count: usize| {
		record
			.splitn(count, |byte| *byte == b' ')
			.nth(count.saturating_sub(1))
	};
	if record.starts_with(HEADER_PREFIX) {
		Some(Status::Settled)
	} else if let Some(path) = record.strip_prefix(UNTRACKED_PREFIX) {
		Some(if path.ends_with(b"/") {
			Status::Nested
		} else if is_in_version_store(&path_of(path)) {
			Status::Settled
		} else {
			Status::Untracked(path)
		})
	} else if let Some(path) = record.strip_prefix(IGNORED_PREFIX) {
		Some(Status::Ignored(path))
	} else if record.starts_with(UNMERGED_PREFIX) {
		field(UNMERGED_FIELD_COUNT).map(Status::Doubtful)
	} else if record.starts_with(CHANGED_PREFIX) {
		let path = field(CHANGED_FIELD_COUNT)?;
		Some(match *record.get(WORKTREE_STATE_POSITION)? {
			UNCHANGED_IN_WORKTREE => Status::Settled,
			_ => Status::Doubtful(path),
		})
	} else {
		None
	}
}
