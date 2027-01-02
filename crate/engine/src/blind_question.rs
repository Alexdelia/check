use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use trace::{Access, Trace};
use tree::Git;
use verdict::Breakage;

use crate::check_end::{CheckEnd, Verdict, Warning};
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::tracing::RunTrace;

const ANSWERED_LIST: [&[u8]; 14] = [
	b"commondir",
	b"config.worktree",
	b"gc.log",
	b"gc.pid",
	b"gitdir",
	b"hooks",
	b"index",
	b"objects",
	b"packed-refs",
	b"rebase-apply",
	b"rebase-merge",
	b"refs",
	b"rr-cache",
	b"sequencer",
];
const ANSWERED_START_LIST: [&[u8]; 2] = [b"fsmonitor--daemon", b"sharedindex."];
const LOCK: &[u8] = b".lock";
const REPOSITORY: &str = ".git";

pub(crate) fn told_blind(
	job: &CheckJob<'_>,
	execution: &Execution<'_>,
	trace: &io::Result<RunTrace>,
	end: CheckEnd,
) -> CheckEnd {
	let place = &execution.admission.place;
	let (Ok(RunTrace::Traced(known)), Some(git)) = (trace, &job.run.opened.workspace.git) else {
		return end;
	};
	if !place.is_snapshot() {
		return end;
	}
	match unanswered(known, &place.root.join(REPOSITORY), git) {
		Some(name) => blind_end(end, &name, &job.planned.check.name),
		None => end,
	}
}

pub(crate) fn unanswered(trace: &Trace, copy: &Path, git: &Git<'_>) -> Option<PathBuf> {
	let is_known = |name: &Path| {
		[git.git_dir(), git.common_dir()]
			.iter()
			.any(|folder| folder.join(name).symlink_metadata().is_ok())
	};
	trace
		.access_map
		.iter()
		.filter(|(path, access)| {
			**access == Access::Absent && !trace.written_set.contains(*path)
		})
		.filter_map(|(path, _)| path.strip_prefix(copy).ok())
		.find(|name| !is_answered(name) && is_known(name))
		.map(Path::to_path_buf)
}

fn blind_end(end: CheckEnd, name: &Path, check: &str) -> CheckEnd {
	let message = format!(
		"it asked git for {name}, which a copy of the files does not have",
		name = Path::new(REPOSITORY).join(name).display()
	);
	let help = Some(format!("run it by hand: check {check}"));
	if end.verdict == Verdict::Passed {
		return CheckEnd {
			verdict: Verdict::Broken(Breakage {
				help,
				message,
				missing_program: None,
			}),
			..end
		};
	}
	let mut told = end;
	told.warning_list.push(Warning {
		help,
		..Warning::new(message)
	});
	told
}

fn is_answered(name: &Path) -> bool {
	let Some(first) = name.iter().next().map(OsStrExt::as_bytes) else {
		return true;
	};
	let is_state_of_the_worktree = first
		.iter()
		.all(|byte| byte.is_ascii_uppercase() || *byte == b'_');
	is_state_of_the_worktree
		|| ANSWERED_LIST.contains(&first)
		|| ANSWERED_START_LIST
			.iter()
			.any(|start| first.starts_with(start))
		|| name.as_os_str().as_bytes().ends_with(LOCK)
}
