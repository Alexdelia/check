use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

use crate::Link;

const C_LIBRARY_LIST: [&[u8]; 12] = [
	b"atomic", b"c", b"dl", b"gcc", b"gcc_eh", b"gcc_s", b"m", b"pthread", b"rt", b"stdc++",
	b"unwind", b"util",
];

pub(crate) fn unfound_library(link: &Link) -> Option<&OsStr> {
	link.unfound_list
		.iter()
		.find(|name| !is_of_c_library(name))
		.map(OsString::as_os_str)
}

fn is_of_c_library(name: &OsString) -> bool {
	let text = name.as_bytes();
	let plain = text
		.strip_prefix(b":lib")
		.and_then(|file| file.strip_suffix(b".a"))
		.unwrap_or(text);
	C_LIBRARY_LIST.contains(&plain)
}
