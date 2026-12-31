use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::fs::MetadataExt as _;

use crate::byte_path::{SEPARATOR, is_absolute, joined, normal, parent, path_buf};
use crate::way::LONGEST_LINK_CHAIN;

const DELETED: &[u8] = b" (deleted)";
const DESCRIPTOR: &[u8] = b"fd";
const DOOR_LIST: [&[u8]; 3] = [b"cwd", b"exe", b"root"];
const OWN_DOOR_LIST: [(&[u8], &str); 6] = [
	(b"/dev/fd", "/fd"),
	(b"/dev/stderr", "/fd/2"),
	(b"/dev/stdin", "/fd/0"),
	(b"/dev/stdout", "/fd/1"),
	(b"/proc/self", ""),
	(b"/proc/thread-self", ""),
];

pub(crate) fn at_door(path: &[u8]) -> Option<(&[u8], &[u8])> {
	let mut step_list = path.split(|byte| *byte == SEPARATOR).skip(1);
	let mut taken = Vec::new();
	let mut step = || {
		let next = step_list.next()?;
		taken.push(next.len());
		Some(next)
	};
	let is_process = step()? == b"proc" && is_number(step()?);
	let mut name = step().filter(|_| is_process)?;
	if name == b"task" {
		name = Some(step()?)
			.filter(|thread| is_number(thread))
			.and_then(|_| step())?;
	}
	let is_door = DOOR_LIST.contains(&name) || (name == DESCRIPTOR && is_number(step()?));
	let length = taken.into_iter().fold(0_usize, |whole, one| {
		whole.saturating_add(one).saturating_add(1)
	});
	is_door.then(|| path.split_at_checked(length)).flatten()
}

fn first_link(path: &[u8]) -> Option<(&[u8], Vec<u8>, &[u8])> {
	path.iter()
		.enumerate()
		.skip(1)
		.filter_map(|(at, byte)| (*byte == SEPARATOR).then_some(at))
		.chain([path.len()])
		.find_map(|at| {
			let (link, rest) = path.split_at_checked(at)?;
			Some((link, link_text(link)?, rest))
		})
}

pub(crate) fn folder_behind(door: &[u8]) -> io::Result<Option<Vec<u8>>> {
	let link = path_buf(door.to_vec());
	let target = fs::read_link(&link)?.into_os_string().into_vec();
	let is_gone = target.ends_with(DELETED) && fs::metadata(&link)?.nlink() == 0;
	Ok((!is_gone).then_some(target))
}

pub(crate) fn followed_to_a_door(path: Vec<u8>, thread: u32) -> Option<Vec<u8>> {
	let mut current = through_own_door(path, thread);
	for _ in 0..LONGEST_LINK_CHAIN {
		if at_door(&current).is_some() {
			return Some(current);
		}
		let (link, target, rest) = first_link(&current)?;
		let next = [joined(parent(link), &target).as_slice(), rest].concat();
		current = through_own_door(next, thread);
	}
	None
}

fn is_number(step: &[u8]) -> bool {
	!step.is_empty() && step.iter().all(u8::is_ascii_digit)
}

pub(crate) fn link_text(link: &[u8]) -> Option<Vec<u8>> {
	fs::read_link(path_buf(link.to_vec()))
		.ok()
		.map(|target| target.into_os_string().into_vec())
}

pub(crate) fn outside_a_door(path: Vec<u8>) -> io::Result<Vec<u8>> {
	let Some((door, rest)) = at_door(&path).filter(|(_, rest)| !rest.is_empty()) else {
		return Ok(path);
	};
	match folder_behind(door) {
		Ok(Some(folder)) if is_absolute(&folder) => Ok(normal([folder.as_slice(), rest].concat())),
		Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
		_ => Ok(path),
	}
}

pub(crate) fn through_own_door(path: Vec<u8>, thread: u32) -> Vec<u8> {
	let clean = normal(path);
	OWN_DOOR_LIST
		.iter()
		.find_map(|(own, door)| {
			let rest = clean.strip_prefix(*own)?;
			matches!(rest.first(), None | Some(&SEPARATOR))
				.then(|| [format!("/proc/{thread}{door}").as_bytes(), rest].concat())
		})
		.unwrap_or(clean)
}
