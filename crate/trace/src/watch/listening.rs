use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr};
use std::os::unix::ffi::OsStrExt as _;

use crate::watch::door::link_text;

const ABSTRACT: u8 = b'@';
const HEXADECIMAL: u32 = 16;
const INTERNET_LIST: [(&str, Option<&str>); 4] = [
	("tcp", Some(LISTENS)),
	("tcp6", Some(LISTENS)),
	("udp", None),
	("udp6", None),
];
const LISTENS: &str = "0A";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Door {
	Abstract(Vec<u8>),
	Internet(SocketAddr),
}

impl Door {
	pub(crate) fn has_nobody_behind(&self) -> bool {
		match self {
			Self::Abstract(name) => is_free_name(name),
			Self::Internet(address) => {
				is_of_this_machine(address.ip()) && is_free_port(address.port())
			}
		}
	}

	pub(crate) fn name(&self) -> Vec<u8> {
		match self {
			Self::Abstract(name) => name.clone(),
			Self::Internet(address) => address.to_string().into_bytes(),
		}
	}

	fn named(name: &OsStr) -> Option<Self> {
		if name.as_bytes().first() == Some(&ABSTRACT) {
			return Some(Self::Abstract(name.as_bytes().to_vec()));
		}
		name.to_str()?.parse().ok().map(Self::Internet)
	}
}

pub(crate) fn has_port(text: &str, wanted_state: Option<&str>, port: u16) -> bool {
	text.lines().skip(1).any(|line| {
		let mut word_list = line.split_whitespace().skip(1);
		let found = word_list
			.next()
			.and_then(|local| local.rsplit_once(':'))
			.and_then(|(_, number)| u16::from_str_radix(number, HEXADECIMAL).ok());
		let state = word_list.nth(1);
		found == Some(port) && wanted_state.is_none_or(|wanted| state == Some(wanted))
	})
}

pub(crate) fn has_socket(text: &[u8], name: &[u8]) -> bool {
	let shown: Vec<u8> = name
		.iter()
		.map(|byte| if *byte == 0 { b'@' } else { *byte })
		.collect();
	let end = [b" ", shown.as_slice()].concat();
	shown.contains(&b'\n')
		|| text
			.split(|byte| *byte == b'\n')
			.any(|line| line.ends_with(&end))
}

fn is_free_name(name: &[u8]) -> bool {
	fs::read("/proc/net/unix").is_ok_and(|text| !has_socket(&text, name))
}

fn is_free_port(port: u16) -> bool {
	INTERNET_LIST.iter().all(|(table, wanted_state)| {
		match fs::read_to_string(format!("/proc/net/{table}")) {
			Ok(text) => !has_port(&text, *wanted_state, port),
			Err(error) => error.kind() == ErrorKind::NotFound,
		}
	})
}

pub(crate) fn is_in_own_network(thread: u32) -> bool {
	let own = link_text(b"/proc/thread-self/ns/net");
	own.is_some() && own == link_text(format!("/proc/{thread}/ns/net").as_bytes())
}

#[must_use]
pub fn refuses(address: &OsStr) -> bool {
	Door::named(address).is_some_and(|door| door.has_nobody_behind())
}

const fn is_of_this_machine(address: IpAddr) -> bool {
	let known = address.to_canonical();
	known.is_loopback() || known.is_unspecified()
}
