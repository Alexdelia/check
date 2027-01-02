use std::ffi::OsStr;
use std::fs;
use std::os::fd::AsRawFd as _;
use std::os::linux::net::SocketAddrExt as _;
use std::os::unix::net::{SocketAddr as SocketAddrUnix, UnixListener};
use std::process;

use rustix::net::{
	AddressFamily, Ipv4Addr, SocketAddrV4, SocketFlags, SocketType, bind, getsockname, listen,
	socket_with,
};

use crate::Refused;
use crate::watch::caller_socket::{protocol_behind, socket_behind};
use crate::watch::listening::{Behind, Door, listening_list, refuses};
use crate::watch::port_question::asked_holder_list;
use crate::watch::port_table::read_holder_list;
use crate::watch::protocol::Protocol;

const UNIX: &[u8] = b"Num RefCount Protocol Flags Type St Inode Path
0000000000000000: 00000002 00000000 00010000 0001 01 11 @a@b
0000000000000000: 00000002 00000000 00000000 0001 03 13 @a@b
0000000000000000: 00000002 00000000 00000000 0002 01 14 @post
0000000000000000: 00000002 00000000 00010000 0001 01 12 /run/a
";

#[test]
fn abstract_socket_is_found_by_its_whole_name() {
	assert_eq!(listening_list(UNIX, b"@a\0b"), [11]);
	assert_eq!(listening_list(UNIX, b"@a"), Vec::<u64>::new());
	assert_eq!(listening_list(UNIX, b"@b"), Vec::<u64>::new());
	assert_eq!(listening_list(UNIX, b"@post"), [14]);
	let unreadable = Door::Abstract(b"@cannot be\nfound".to_vec());
	assert_eq!(unreadable.behind(), Behind::Unknown);
}

#[test]
fn door_of_another_machine_is_never_known_to_be_free() {
	for address in ["192.0.2.1:1", "[2001:db8::1]:1"] {
		let door = Door::Internet(address.parse().unwrap(), Protocol::Stream);
		assert_eq!(door.behind(), Behind::Unknown);
	}
}

#[test]
fn abstract_socket_is_free_until_somebody_listens() {
	let name = format!("check-trace-{number}", number = process::id());
	let door = Door::Abstract([b"@", name.as_bytes()].concat());
	assert_eq!(door.behind(), Behind::Nobody);
	let address = SocketAddrUnix::from_abstract_name(&name).unwrap();
	let listener = UnixListener::bind_addr(&address).unwrap();
	assert!(matches!(door.behind(), Behind::Somebody(list) if list.len() == 1));
	drop(listener);
	assert_eq!(door.behind(), Behind::Nobody);
}

#[test]
fn socket_behind_a_port_is_the_one_its_holder_has() {
	for (kind, protocol) in [
		(SocketType::STREAM, Protocol::Stream),
		(SocketType::DGRAM, Protocol::Datagram),
	] {
		let socket = socket_with(AddressFamily::INET, kind, SocketFlags::CLOEXEC, None).unwrap();
		bind(&socket, &SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).unwrap();
		if protocol == Protocol::Stream {
			listen(&socket, 1).unwrap();
		}
		let open = SocketAddrV4::try_from(getsockname(&socket).unwrap()).unwrap();
		let number = socket.as_raw_fd();
		let link = format!("/proc/self/fd/{number}");
		assert_eq!(protocol_behind(&link), Some(protocol));
		let own = socket_behind(&link).unwrap();
		let door = Door::Internet(open.into(), protocol);
		assert_eq!(door.behind(), Behind::Somebody(vec![own]));
		let read = read_holder_list(protocol, open.port()).unwrap();
		assert_eq!(read.len(), 1);
		assert_eq!(read[0].socket, own);
		if let Ok(asked) = asked_holder_list(protocol, open.port()) {
			assert_eq!(asked, read);
		} else {
			assert!(!fs::exists("/sys/module/inet_diag").unwrap());
		}
	}
}

#[test]
fn refusal_is_asked_again_by_its_address() {
	let name = format!("@check-trace-refusal-{number}", number = process::id());
	let refused = Refused::Socket(name.clone().into());
	assert!(refuses(&refused.address()));
	let address = SocketAddrUnix::from_abstract_name(name.trim_start_matches('@')).unwrap();
	let listener = UnixListener::bind_addr(&address).unwrap();
	assert!(!refuses(&refused.address()));
	drop(listener);

	let socket = socket_with(
		AddressFamily::INET,
		SocketType::STREAM,
		SocketFlags::CLOEXEC,
		None,
	)
	.unwrap();
	bind(&socket, &SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).unwrap();
	listen(&socket, 1).unwrap();
	let open = SocketAddrV4::try_from(getsockname(&socket).unwrap()).unwrap();
	let port = Refused::Port(open.to_string());
	assert!(!refuses(&port.address()));
	for unknown in ["192.0.2.1:1", "no address"] {
		assert!(!refuses(OsStr::new(unknown)), "{unknown}");
	}
}
