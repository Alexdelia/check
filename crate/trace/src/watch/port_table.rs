use std::fs;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::watch::port_holder::PortHolder;
use crate::watch::protocol::Protocol;

const HEXADECIMAL: u32 = 16;
const LISTENS: &str = "0A";
const WORD: usize = 8;

fn address_of(text: &str) -> Option<IpAddr> {
	let byte_list: Vec<u8> = text
		.as_bytes()
		.chunks(WORD)
		.map(|word| u32::from_str_radix(str::from_utf8(word).ok()?, HEXADECIMAL).ok())
		.collect::<Option<Vec<u32>>>()?
		.into_iter()
		.flat_map(u32::to_le_bytes)
		.collect();
	<[u8; 4]>::try_from(byte_list.as_slice())
		.map(|four| IpAddr::V4(Ipv4Addr::from(four)))
		.or_else(|_| {
			<[u8; 16]>::try_from(byte_list.as_slice()).map(|all| IpAddr::V6(Ipv6Addr::from(all)))
		})
		.ok()
}

pub(crate) fn holders_in(
	text: &str,
	wanted_state: Option<&str>,
	port: u16,
) -> io::Result<Vec<PortHolder>> {
	text.lines()
		.skip(1)
		.filter_map(|line| {
			let word_list: Vec<&str> = line.split_whitespace().collect();
			let [_, local, _, state, _, _, _, _, _, socket, ..] = word_list.as_slice() else {
				return Some(Err(ErrorKind::InvalidData.into()));
			};
			let (address, number) = local.rsplit_once(':')?;
			if u16::from_str_radix(number, HEXADECIMAL) != Ok(port)
				|| wanted_state.is_some_and(|wanted| wanted != *state)
			{
				return None;
			}
			let holder =
				address_of(address)
					.zip(socket.parse().ok())
					.map(|(known, number_of_it)| PortHolder {
						address: known,
						socket: number_of_it,
					});
			Some(holder.ok_or_else(|| ErrorKind::InvalidData.into()))
		})
		.collect()
}

pub(crate) fn read_holder_list(protocol: Protocol, port: u16) -> io::Result<Vec<PortHolder>> {
	let (table_list, wanted_state) = match protocol {
		Protocol::Datagram => (["udp", "udp6"], None),
		Protocol::Stream => (["tcp", "tcp6"], Some(LISTENS)),
	};
	let mut found = Vec::new();
	for table in table_list {
		match fs::read_to_string(format!("/proc/net/{table}")) {
			Ok(text) => found.extend(holders_in(&text, wanted_state, port)?),
			Err(error) if error.kind() == ErrorKind::NotFound => {}
			Err(error) => return Err(error),
		}
	}
	Ok(found)
}
