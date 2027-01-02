use crate::change_time::ChangeTime;
use crate::record::{entry_of, split_once};
use crate::{Entry, EntryKind};

const CHANGE_TIME_PREFIX: &[u8] = b"  ctime: ";
const FOLDER_SUFFIX: &[u8] = b"/";
const MERGED_STAGE: &[u8] = b"0";
const SKIP_WORKTREE_TAG: u8 = b'S';
const STAT_LINE_COUNT: usize = 5;

#[derive(Clone, Copy, Debug)]
pub(crate) struct TrackedFile<'output> {
	change_time: ChangeTime,
	entry: Entry,
	is_trusted: bool,
	path: &'output [u8],
}

impl<'output> TrackedFile<'output> {
	pub(crate) const fn change_time(&self) -> ChangeTime {
		self.change_time
	}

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

fn change_time(stat: &[u8]) -> Option<ChangeTime> {
	let line = stat.split(|byte| *byte == b'\n').next()?;
	ChangeTime::parse(line.strip_prefix(CHANGE_TIME_PREFIX)?)
}

pub(crate) fn split_stat(output: &[u8]) -> Option<(&[u8], &[u8])> {
	let end = output
		.iter()
		.enumerate()
		.filter(|located| *located.1 == b'\n')
		.nth(STAT_LINE_COUNT.checked_sub(1)?)?
		.0;
	output.split_at_checked(end.checked_add(1)?)
}

fn tracked_file<'output>(record: &'output [u8], stat: &[u8]) -> Option<TrackedFile<'output>> {
	let (header, path) = split_once(record, b'\t')?;
	if path.ends_with(FOLDER_SUFFIX) {
		return None;
	}
	let mut field_list = header.split(|byte| *byte == b' ');
	let tag = *field_list.next()?.first()?;
	let entry = entry_of(field_list.next()?, field_list.next()?)?;
	let stage = field_list.next()?;
	Some(TrackedFile {
		change_time: change_time(stat)?,
		entry,
		is_trusted: stage == MERGED_STAGE
			&& entry.kind != EntryKind::Submodule
			&& tag != SKIP_WORKTREE_TAG
			&& !tag.is_ascii_lowercase(),
		path,
	})
}

pub(crate) fn tracked_file_list(output: &[u8]) -> Option<Vec<TrackedFile<'_>>> {
	let mut file_list = Vec::new();
	let mut remaining = output;
	while !remaining.is_empty() {
		let (record, after) = split_once(remaining, 0)?;
		let (stat, next) = split_stat(after)?;
		file_list.push(tracked_file(record, stat)?);
		remaining = next;
	}
	Some(file_list)
}
