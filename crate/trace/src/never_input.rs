use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::byte_path::{has_parent_step, lexical};

const FILE_LIST: [&[u8]; 2] = [b"/etc/ld-nix.so.preload", b"/etc/ld.so.cache"];

const FOLDER_LIST: [&[u8]; 5] = [b"/dev", b"/proc", b"/run/nscd", b"/sys", b"/var/run/nscd"];

const STORE: &[u8] = b"/nix/store/";

pub(crate) fn is_in_store(path: &Path) -> bool {
	path.as_os_str().as_bytes().starts_with(STORE)
}

pub(crate) fn is_never_input(path: &[u8]) -> bool {
	is_left_out(path)
		&& (!has_parent_step(path) || is_left_out(lexical(path).as_os_str().as_bytes()))
}

fn is_left_out(path: &[u8]) -> bool {
	path.starts_with(STORE)
		|| FILE_LIST.contains(&path)
		|| FOLDER_LIST.iter().any(|folder| {
			path.strip_prefix(*folder)
				.is_some_and(|rest| matches!(rest.first(), None | Some(b'/')))
		})
}
