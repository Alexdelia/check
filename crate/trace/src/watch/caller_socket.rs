use std::collections::BTreeSet;
use std::fs;

use rustix::fs::getxattr;

use crate::watch::caller::{descriptor_of, place_link};
use crate::watch::door::link_text;
use crate::watch::protocol::Protocol;

const LONGEST_NAME: usize = 32;
const NAME_OF_PROTOCOL: &str = "system.sockprotoname";
const SOCKET: &[u8] = b"socket:[";

pub(crate) fn socket_behind(link: &str) -> Option<u64> {
	let target = link_text(link.as_bytes())?;
	let number = target.strip_prefix(SOCKET)?.strip_suffix(b"]")?;
	str::from_utf8(number).ok()?.parse().ok()
}

pub(crate) fn protocol_behind(link: &str) -> Option<Protocol> {
	let mut name = [0; LONGEST_NAME];
	let length = getxattr(link, NAME_OF_PROTOCOL, &mut name).ok()?;
	Protocol::named(name.get(..length)?)
}

pub(crate) fn socket_link(thread: u32, argument: u64) -> String {
	place_link(thread, descriptor_of(argument))
}

pub(crate) fn socket_set_of(process: u32) -> BTreeSet<u64> {
	let folder = format!("/proc/{process}/fd");
	fs::read_dir(&folder)
		.into_iter()
		.flatten()
		.filter_map(|entry| {
			let name = entry.ok()?.file_name();
			socket_behind(&format!("{folder}/{name}", name = name.to_str()?))
		})
		.collect()
}
