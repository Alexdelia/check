use std::fs;
use std::os::fd::OwnedFd;

use rustix::net::{
	AddressFamily, Ipv4Addr, SocketAddrV4, SocketFlags, SocketType, bind, getsockname, listen,
	socket_with,
};
use tempfile::TempDir;

use crate::Access;
use crate::action::{Action, ActionKind};
use crate::byte_path::path_buf;
use crate::path_use::Moment;
use crate::run_log::RunLog;
use crate::unseen::Unseen;
use crate::watch::doubt::{Doubt, DoubtList, Sign};
use crate::watch::listening::{Behind, Door};
use crate::watch::process_state::Underway;
use crate::watch::protocol::Protocol;
use crate::watch::thing::stamp_at;

const LOOKER_LINE: u64 = 2;
const REMOVER: u32 = 1;
const REMOVER_LINE: u64 = 1;

fn listener_at(address: SocketAddrV4) -> OwnedFd {
	let socket = socket_with(
		AddressFamily::INET,
		SocketType::STREAM,
		SocketFlags::CLOEXEC,
		None,
	)
	.unwrap();
	bind(&socket, &address).unwrap();
	listen(&socket, 1).unwrap();
	socket
}

#[test]
fn file_seen_before_its_removal_is_an_input() {
	let folder = TempDir::new().unwrap();
	let file = folder.path().canonicalize().unwrap().join("input");
	fs::write(&file, "good\n").unwrap();
	let path = file.as_os_str().as_encoded_bytes().to_vec();
	let mut doubt_list = DoubtList::default();
	let mut run_log = RunLog::default();
	let doubt = Doubt {
		done: vec![Action::new(ActionKind::Remove, path.clone())],
		otherwise: Vec::new(),
		sign: Sign::Gone {
			before: stamp_at(&path).unwrap(),
			path: path.clone(),
		},
	};
	let call = Underway {
		number: 0,
		thread: REMOVER,
	};
	doubt_list.add(doubt, call, REMOVER_LINE);
	assert!(!doubt_list.has_happened(REMOVER));
	doubt_list.postpone(LOOKER_LINE);
	run_log.done(Action::note(path.clone(), Moment::Read, true), LOOKER_LINE);
	fs::remove_file(&file).unwrap();
	assert!(doubt_list.has_happened(REMOVER));
	for settled in doubt_list.close_all() {
		for action in settled.action_list {
			run_log.done(action, settled.line);
		}
	}
	let trace = run_log.into_trace();
	assert_eq!(trace.access_map.get(&path_buf(path)), Some(&Access::Read));
}

#[test]
fn stranger_that_takes_a_free_port_during_a_call_is_told() {
	let first = listener_at(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0));
	let address = SocketAddrV4::try_from(getsockname(&first).unwrap()).unwrap();
	let door = Door::Internet(address.into(), Protocol::Stream);
	drop(first);
	assert_eq!(door.behind(), Behind::Nobody);
	let mut doubt_list = DoubtList::default();
	let doubt = Doubt {
		done: Vec::new(),
		otherwise: Vec::new(),
		sign: Sign::Opened(door),
	};
	let call = Underway {
		number: 0,
		thread: REMOVER,
	};
	doubt_list.add(doubt, call, REMOVER_LINE);
	let _stranger = listener_at(address);
	let mut run_log = RunLog::default();
	for settled in doubt_list.close_all() {
		for action in settled.action_list {
			run_log.done(action, settled.line);
		}
	}
	let told = [Unseen::Network(address.to_string())];
	assert_eq!(run_log.into_trace().unseen_list, told);
}
