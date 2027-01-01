use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::byte_path::{has_parent_step, lexical};

const FILE_LIST: [&[u8]; 2] = [b"/etc/ld-nix.so.preload", b"/etc/ld.so.cache"];

const FOLDER_LIST: [&[u8]; 5] = [b"/dev", b"/proc", b"/run/nscd", b"/sys", b"/var/run/nscd"];

const SHARED_MEMORY: &[u8] = b"/dev/shm";

const STORE: &[u8] = b"/nix/store/";

pub(crate) fn is_behind_a_process(path: &[u8]) -> bool {
	let mut step_list = path
		.split(|byte| *byte == b'/')
		.filter(|step| !step.is_empty());
	if step_list.next() != Some(b"proc") || step_list.next().is_none() {
		return false;
	}
	let is_door = match step_list.next() {
		Some(b"cwd" | b"root") => true,
		Some(b"fd") => step_list.next().is_some(),
		_ => false,
	};
	is_door && step_list.next().is_some()
}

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
		|| (FOLDER_LIST.iter().any(|folder| is_within(path, folder))
			&& !is_within(path, SHARED_MEMORY))
}

fn is_within(path: &[u8], folder: &[u8]) -> bool {
	path.strip_prefix(folder)
		.is_some_and(|rest| matches!(rest.first(), None | Some(b'/')))
}
