use std::ffi::OsStr;
use std::fs;
use std::net::SocketAddr;
use std::os::unix::ffi::OsStrExt as _;

use crate::action::{Action, ActionKind};
use crate::socket_key::SocketKey;
use crate::watch::door::link_text;
use crate::watch::port_holder::{holder_list, is_of_this_machine};
use crate::watch::protocol::Protocol;

const ABSTRACT: u8 = b'@';
const ACCEPTS: &str = "00010000";
const DATAGRAM: &str = "0002";
const UNIX_TABLE: &str = "/proc/net/unix";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Behind {
	Nobody,
	Somebody(Vec<u64>),
	Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Door {
	Abstract(Vec<u8>),
	Internet(SocketAddr, Protocol),
}

impl Door {
	pub(crate) fn action_list(&self, behind: &Behind) -> Vec<Action> {
		match behind {
			Behind::Nobody => Vec::new(),
			Behind::Somebody(socket_list) => socket_list
				.iter()
				.map(|socket| Action::visit(self.name(), SocketKey::of_number(*socket)))
				.collect(),
			Behind::Unknown => vec![Action::new(ActionKind::Reach, self.name())],
		}
	}

	pub(crate) fn behind(&self) -> Behind {
		match self {
			Self::Abstract(name) => behind_name(name),
			Self::Internet(address, protocol) => behind_port(*address, *protocol),
		}
	}

	pub(crate) fn name(&self) -> Vec<u8> {
		match self {
			Self::Abstract(name) => name.clone(),
			Self::Internet(address, _) => address.to_string().into_bytes(),
		}
	}
}

fn behind_name(name: &[u8]) -> Behind {
	match fs::read(UNIX_TABLE) {
		Ok(text) if !name.contains(&b'\n') => {
			let socket_list = listening_list(&text, name);
			if socket_list.is_empty() {
				Behind::Nobody
			} else {
				Behind::Somebody(socket_list)
			}
		}
		_ => Behind::Unknown,
	}
}

fn behind_port(address: SocketAddr, protocol: Protocol) -> Behind {
	let Some(holder_list) = is_of_this_machine(address)
		.then(|| holder_list(protocol, address.port()).ok())
		.flatten()
	else {
		return Behind::Unknown;
	};
	if holder_list.is_empty() {
		return Behind::Nobody;
	}
	let wanted = address.ip().to_canonical();
	let socket_list: Vec<u64> = holder_list
		.into_iter()
		.filter(|holder| holder.may_answer(wanted))
		.map(|holder| holder.socket)
		.collect();
	if socket_list.is_empty() {
		Behind::Unknown
	} else {
		Behind::Somebody(socket_list)
	}
}

pub(crate) fn is_in_own_network(thread: u32) -> bool {
	let own = link_text(b"/proc/thread-self/ns/net");
	own.is_some() && own == link_text(format!("/proc/{thread}/ns/net").as_bytes())
}

pub(crate) fn listening_list(text: &[u8], name: &[u8]) -> Vec<u64> {
	let shown: Vec<u8> = name
		.iter()
		.map(|byte| if *byte == 0 { ABSTRACT } else { *byte })
		.collect();
	let end = [b" ", shown.as_slice()].concat();
	text.split(|byte| *byte == b'\n')
		.filter_map(|line| str::from_utf8(line.strip_suffix(end.as_slice())?).ok())
		.filter_map(|line| {
			let word_list: Vec<&str> = line.split_whitespace().collect();
			let [_, _, _, flag_set, kind, _, number] = word_list.as_slice() else {
				return None;
			};
			(*flag_set == ACCEPTS || *kind == DATAGRAM)
				.then(|| number.parse().ok())
				.flatten()
		})
		.collect()
}

#[must_use]
pub fn refuses(address: &OsStr) -> bool {
	if address.as_bytes().first() == Some(&ABSTRACT) {
		return Door::Abstract(address.as_bytes().to_vec()).behind() == Behind::Nobody;
	}
	address
		.to_str()
		.and_then(|text| text.parse().ok())
		.is_some_and(|known| {
			Protocol::EVERY
				.iter()
				.all(|protocol| Door::Internet(known, *protocol).behind() == Behind::Nobody)
		})
}
