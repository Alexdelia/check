use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::panic::resume_unwind;
use std::thread;

use capture::{Call, Captured};

use crate::git_env::Config;
use crate::record::{entry_of, record_list, split_once};
use crate::{Entry, EntryKind, Git, GitError};

const ATTEMPT_LIMIT: usize = 10;
const CHANGED_PREFIX: &[u8] = b"1 ";
const CHANGED_FIELD_COUNT: usize = 9;
const HEADER_PREFIX: &[u8] = b"# ";
const MERGED_STAGE: &[u8] = b"0";
const SKIP_WORKTREE_TAG: u8 = b'S';
const STATUS_CONFIG_LIST: [Config; 2] = [("core.fileMode", "true"), ("core.symlinks", "true")];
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
	Settled,
	Untracked(&'output [u8]),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tracked<'output> {
	entry: Entry,
	is_trusted: bool,
	path: &'output [u8],
}

impl Listing {
	pub(crate) fn of(git: &Git<'_>) -> Result<Self, GitError> {
		let index_call = git.steady_call(&["ls-files", "--stage", "-v", "-z"]);
		let status_call = git.steady_call_with(
			&[
				"status",
				"--porcelain=v2",
				"-z",
				"--untracked-files=all",
				"--ignored=no",
				"--ignore-submodules=all",
				"--no-renames",
			],
			&STATUS_CONFIG_LIST,
		);
		for _ in 0..ATTEMPT_LIMIT {
			let stamp = index_stamp(git);
			let (index, status) = both(git, &index_call, &status_call);
			if index_stamp(git) == stamp {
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

	pub(crate) fn tracked_list(&self) -> Result<Vec<Tracked<'_>>, GitError> {
		record_list(&self.index_output)
			.map(tracked)
			.collect::<Option<_>>()
			.ok_or_else(|| GitError::output(&self.index_call))
	}
}

impl<'output> Tracked<'output> {
	pub(crate) const fn entry(&self) -> Entry {
		self.entry
	}

	pub(crate) const fn is_trusted(&self) -> bool {
		self.is_trusted
	}

	pub(crate) const fn path(&self) -> &'output [u8] {
		self.path
	}
}

fn both(
	git: &Git<'_>,
	index_call: &Call,
	status_call: &Call,
) -> (Result<Captured, GitError>, Result<Captured, GitError>) {
	thread::scope(|scope| {
		let index = scope.spawn(|| git.passed(index_call));
		let status = git.passed(status_call);
		let joined = index
			.join()
			.unwrap_or_else(|payload| resume_unwind(payload));
		(joined, status)
	})
}

fn complete(call: &Call, captured: Captured) -> Result<Captured, GitError> {
	let error_text = captured.error_text();
	error_text
		.lines()
		.find(|line| line.contains(UNREADABLE_DIRECTORY))
		.map_or(Ok(captured), |line| Err(GitError::refused(call, line)))
}

pub(crate) fn index_stamp(git: &Git<'_>) -> Option<(u64, u64, i64, i64)> {
	let metadata = fs::metadata(git.git_dir().join("index")).ok()?;
	Some((
		metadata.ino(),
		metadata.size(),
		metadata.mtime(),
		metadata.mtime_nsec(),
	))
}

fn status(record: &[u8]) -> Option<Status<'_>> {
	let field = |count: usize| {
		record
			.splitn(count, |byte| *byte == b' ')
			.nth(count.saturating_sub(1))
	};
	if record.starts_with(HEADER_PREFIX) {
		Some(Status::Settled)
	} else if let Some(path) = record.strip_prefix(UNTRACKED_PREFIX) {
		let is_nested_repository = path.ends_with(b"/");
		Some(if is_nested_repository {
			Status::Settled
		} else {
			Status::Untracked(path)
		})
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

fn tracked(record: &[u8]) -> Option<Tracked<'_>> {
	let (header, path) = split_once(record, b'\t')?;
	let mut field_list = header.split(|byte| *byte == b' ');
	let tag = *field_list.next()?.first()?;
	let entry = entry_of(field_list.next()?, field_list.next()?)?;
	let stage = field_list.next()?;
	Some(Tracked {
		entry,
		is_trusted: stage == MERGED_STAGE
			&& entry.kind != EntryKind::Submodule
			&& tag != SKIP_WORKTREE_TAG
			&& !tag.is_ascii_lowercase(),
		path,
	})
}
