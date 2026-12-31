use rustix::fs::OFlags;

use crate::path_use::Moment;

const LOOK_LIST: [OFlags; 2] = [OFlags::PATH, OFlags::TMPFILE];

pub(crate) fn moment_list(flag: OFlags) -> &'static [Moment] {
	if LOOK_LIST.iter().any(|look| flag.contains(*look)) {
		&[Moment::Stat]
	} else if flag.contains(OFlags::CREATE) {
		moment_list_of_creation(flag)
	} else {
		moment_list_of_existing(flag)
	}
}

const fn moment_list_of_creation(flag: OFlags) -> &'static [Moment] {
	if flag.contains(OFlags::EXCL) {
		&[Moment::Absent, Moment::Write]
	} else if flag.contains(OFlags::TRUNC) {
		&[Moment::Write]
	} else if flag.contains(OFlags::WRONLY) {
		&[Moment::Create, Moment::Keep]
	} else if flag.contains(OFlags::RDWR) {
		&[Moment::Create, Moment::Read, Moment::Keep]
	} else {
		&[Moment::Create, Moment::Read]
	}
}

const fn moment_list_of_existing(flag: OFlags) -> &'static [Moment] {
	if flag.contains(OFlags::TRUNC) {
		&[Moment::Exist, Moment::Write]
	} else if flag.contains(OFlags::WRONLY) {
		&[Moment::Exist, Moment::Keep]
	} else if flag.contains(OFlags::RDWR) {
		&[Moment::Read, Moment::Keep]
	} else if flag.contains(OFlags::DIRECTORY) {
		&[Moment::Stat]
	} else {
		&[Moment::Read]
	}
}
