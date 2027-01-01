use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

const NAME_LIST: [&str; 21] = [
	"branches",
	"config",
	"config.worktree",
	"description",
	"gc.log",
	"gc.pid",
	"hooks",
	"index",
	"info",
	"logs",
	"modules",
	"objects",
	"packed-refs",
	"rebase-apply",
	"rebase-merge",
	"refs",
	"reftable",
	"rr-cache",
	"sequencer",
	"shallow",
	"worktrees",
];
const START_LIST: [&[u8]; 2] = [b"index.", b"sharedindex."];
const WORD_LINK: u8 = b'_';

pub(crate) fn is_repository_name(below: &Path) -> bool {
	let Some(name) = below.components().next() else {
		return true;
	};
	let first = name.as_os_str();
	let byte_list = first.as_bytes();
	NAME_LIST.iter().any(|known| first == *known)
		|| START_LIST.iter().any(|start| byte_list.starts_with(start))
		|| byte_list
			.iter()
			.all(|byte| byte.is_ascii_uppercase() || *byte == WORD_LINK)
}
