use std::os::unix::ffi::OsStrExt;
use std::path::Path;

const DIGIT_COUNT_LIST: [usize; 2] = [38, 62];
const INDEX: &[u8] = b"index";
const LOCK: &[u8] = b".lock";
const OBJECT_FOLDER: &[u8] = b"objects";
const PASSING_LIST: [&[u8]; 6] = [
	b"AUTO_MERGE",
	b"COMMIT_EDITMSG",
	b"FETCH_HEAD",
	b"ORIG_HEAD",
	b"gc.log",
	b"gc.pid",
];
const PREFIX_DIGIT_COUNT: usize = 2;
const SHARED_INDEX_START: &[u8] = b"sharedindex.";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RepositoryPart {
	Index,
	LooseObject,
	Object,
	Other,
	Passing,
}

impl RepositoryPart {
	pub(crate) fn of(below: &Path) -> Self {
		let name_list: Vec<&[u8]> = below.iter().map(OsStrExt::as_bytes).collect();
		match name_list.as_slice() {
			[OBJECT_FOLDER, prefix, rest] if is_object_name(prefix, rest) => Self::LooseObject,
			[OBJECT_FOLDER, ..] => Self::Object,
			[name] if is_index(name) => Self::Index,
			[name] if PASSING_LIST.contains(name) => Self::Passing,
			[.., name] if name.ends_with(LOCK) => Self::Passing,
			_ => Self::Other,
		}
	}
}

fn is_index(name: &[u8]) -> bool {
	name == INDEX || (name.starts_with(SHARED_INDEX_START) && !name.ends_with(LOCK))
}

fn is_object_name(prefix: &[u8], rest: &[u8]) -> bool {
	prefix.len() == PREFIX_DIGIT_COUNT
		&& DIGIT_COUNT_LIST.contains(&rest.len())
		&& prefix.iter().chain(rest).all(u8::is_ascii_hexdigit)
}
