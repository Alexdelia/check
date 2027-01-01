use std::os::linux::net::SocketAddrExt as _;
use std::os::unix::net::{SocketAddr as SocketAddrUnix, UnixListener};
use std::process;

use crate::watch::listening::{Door, has_port, has_socket};

const TCP: &str = "  sl  local_address rem_address   st tx_queue
   0: 0100007F:0277 00000000:0000 0A 00000000:00000000
   1: 0100007F:1F90 0100007F:0277 01 00000000:00000000
";
const UNIX: &[u8] = b"Num RefCount Protocol Flags Type St Inode Path
0000000000000000: 00000002 00000000 00010000 0001 01 11 @a@b
0000000000000000: 00000002 00000000 00010000 0001 01 12 /run/a
";

#[test]
fn only_a_port_that_listens_is_open() {
	assert!(has_port(TCP, Some("0A"), 0x0277));
	assert!(!has_port(TCP, Some("0A"), 0x1f90));
	assert!(has_port(TCP, None, 0x1f90));
	assert!(!has_port(TCP, None, 1));
}

#[test]
fn abstract_socket_is_found_by_its_whole_name() {
	assert!(has_socket(UNIX, b"@a\0b"));
	assert!(!has_socket(UNIX, b"@a"));
	assert!(!has_socket(UNIX, b"@b"));
	assert!(has_socket(UNIX, b"@cannot be\nfound"));
}

#[test]
fn door_of_another_machine_is_never_known_to_be_free() {
	for address in ["192.0.2.1:1", "[2001:db8::1]:1"] {
		assert!(!Door::Internet(address.parse().unwrap()).has_nobody_behind());
	}
}

#[test]
fn abstract_socket_is_free_until_somebody_listens() {
	let name = format!("check-trace-{number}", number = process::id());
	let door = Door::Abstract([b"@", name.as_bytes()].concat());
	assert!(door.has_nobody_behind());
	let address = SocketAddrUnix::from_abstract_name(&name).unwrap();
	let listener = UnixListener::bind_addr(&address).unwrap();
	assert!(!door.has_nobody_behind());
	drop(listener);
	assert!(door.has_nobody_behind());
}
