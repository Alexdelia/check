use std::io::ErrorKind;
use std::net::IpAddr;

use crate::watch::port_holder::PortHolder;
use crate::watch::port_table::holders_in;

const LISTENS: Option<&str> = Some("0A");
const TCP: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:0277 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 11 1 0 100
   1: 0100007F:1F90 0100007F:0277 01 00000000:00000000 00:00000000 00000000  1000        0 12 1 0 100
";
const TCP_6: &str = "  sl  local_address remote_address st
   0: 00000000000000000000000001000000:0277 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 13 1 0 100
";

fn socket_list(text: &str, wanted_state: Option<&str>, port: u16) -> Vec<u64> {
	holders_in(text, wanted_state, port)
		.unwrap()
		.iter()
		.map(|holder| holder.socket)
		.collect()
}

fn holder(address: &str) -> PortHolder {
	PortHolder {
		address: address.parse().unwrap(),
		socket: 1,
	}
}

#[test]
fn only_a_port_that_listens_is_open() {
	assert_eq!(socket_list(TCP, LISTENS, 0x0277), [11]);
	assert_eq!(socket_list(TCP, LISTENS, 0x1f90), Vec::<u64>::new());
	assert_eq!(socket_list(TCP, None, 0x1f90), [12]);
	assert_eq!(socket_list(TCP, None, 1), Vec::<u64>::new());
}

#[test]
fn address_of_a_holder_is_read() {
	let four = holders_in(TCP, LISTENS, 0x0277).unwrap();
	assert_eq!(four[0].address, "127.0.0.1".parse::<IpAddr>().unwrap());
	let six = holders_in(TCP_6, LISTENS, 0x0277).unwrap();
	assert_eq!(six[0].address, "::1".parse::<IpAddr>().unwrap());
}

#[test]
fn line_that_cannot_be_read_is_an_error() {
	let error = holders_in("head\n 0: 0100007F:0277 00:0 0A\n", None, 1).unwrap_err();
	assert_eq!(error.kind(), ErrorKind::InvalidData);
}

#[test]
fn holder_answers_at_its_address_and_at_every_one() {
	for (own, wanted, answers) in [
		("127.0.0.1", "127.0.0.1", true),
		("0.0.0.0", "127.0.0.1", true),
		("::", "127.0.0.1", true),
		("::", "::1", true),
		("::ffff:127.0.0.1", "127.0.0.1", true),
		("127.0.0.1", "0.0.0.0", true),
		("192.0.2.1", "127.0.0.1", false),
		("127.0.0.2", "127.0.0.1", false),
		("0.0.0.0", "::1", false),
	] {
		assert_eq!(
			holder(own).may_answer(wanted.parse().unwrap()),
			answers,
			"{own} {wanted}"
		);
	}
}
