use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::fd::OwnedFd;

use rustix::net::{
	AddressFamily, RecvFlags, SendFlags, SocketFlags, SocketType, netlink, recv, send, socket_with,
};

use crate::watch::port_holder::PortHolder;
use crate::watch::protocol::Protocol;

const ANSWER: u16 = 20;
const ANSWER_LENGTH: usize = 72;
const ASKS_FOR_ALL: u16 = 0x0301;
const END: u16 = 3;
const EVERY_STATE: u32 = u32::MAX;
const FAMILY_LIST: [u8; 2] = [INTERNET, INTERNET_6];
const HEAD_LENGTH: usize = 16;
const INTERNET: u8 = 2;
const INTERNET_6: u8 = 10;
const LISTENS: u32 = 1 << 10;
const LONGEST_ANSWER: usize = 0x8000;
const PLACE_OF_ADDRESS: usize = 8;
const PLACE_OF_NUMBER: usize = 68;
const QUESTION_LENGTH: u32 = 72;
const REST_LENGTH: usize = 46;
const TCP: u8 = 6;
const UDP: u8 = 17;

#[derive(Debug, Default)]
struct Answer {
	holder_list: Vec<PortHolder>,
	is_over: bool,
}

impl Answer {
	fn read(&mut self, text: &[u8]) -> io::Result<()> {
		let mut rest = text;
		while !rest.is_empty() && !self.is_over {
			let length = number(rest, 0).ok_or(ErrorKind::InvalidData)?;
			let size = usize::try_from(length).map_err(io::Error::other)?;
			let message = rest.get(HEAD_LENGTH..size).ok_or(ErrorKind::InvalidData)?;
			match rest.get(4..).and_then(|kind| kind.first_chunk()) {
				Some(kind) if u16::from_le_bytes(*kind) == ANSWER => {
					let holder = holder(message).ok_or(ErrorKind::InvalidData)?;
					self.holder_list.push(holder);
				}
				Some(kind) if u16::from_le_bytes(*kind) == END => self.is_over = true,
				_ => return Err(ErrorKind::Unsupported.into()),
			}
			rest = rest
				.get(size.next_multiple_of(size_of::<u32>())..)
				.unwrap_or_default();
		}
		Ok(())
	}
}

fn answer(socket: &OwnedFd) -> io::Result<Vec<PortHolder>> {
	let mut whole = Answer::default();
	let mut text = vec![0; LONGEST_ANSWER];
	while !whole.is_over {
		let (length, _) = recv(socket, text.as_mut_slice(), RecvFlags::DONTWAIT)?;
		whole.read(text.get(..length).unwrap_or_default())?;
	}
	Ok(whole.holder_list)
}

pub(crate) fn asked_holder_list(protocol: Protocol, port: u16) -> io::Result<Vec<PortHolder>> {
	let socket = socket_with(
		AddressFamily::NETLINK,
		SocketType::DGRAM,
		SocketFlags::CLOEXEC,
		Some(netlink::SOCK_DIAG),
	)?;
	let mut found = Vec::new();
	for family in FAMILY_LIST {
		let asked = question(family, protocol, port);
		let _: usize = send(&socket, &asked, SendFlags::empty())?;
		found.extend(answer(&socket)?);
	}
	Ok(found)
}

fn holder(message: &[u8]) -> Option<PortHolder> {
	if message.len() < ANSWER_LENGTH {
		return None;
	}
	let text = message.get(PLACE_OF_ADDRESS..)?;
	let address = if *message.first()? == INTERNET {
		IpAddr::V4(Ipv4Addr::from(*text.first_chunk::<4>()?))
	} else {
		IpAddr::V6(Ipv6Addr::from(*text.first_chunk::<16>()?))
	};
	Some(PortHolder {
		address,
		socket: number(message, PLACE_OF_NUMBER)?.into(),
	})
}

fn number(text: &[u8], at: usize) -> Option<u32> {
	text.get(at..)?
		.first_chunk()
		.map(|found| u32::from_le_bytes(*found))
}

fn question(family: u8, protocol: Protocol, port: u16) -> Vec<u8> {
	let (kind, state_set) = match protocol {
		Protocol::Datagram => (UDP, EVERY_STATE),
		Protocol::Stream => (TCP, LISTENS),
	};
	[
		QUESTION_LENGTH.to_le_bytes().as_slice(),
		&ANSWER.to_le_bytes(),
		&ASKS_FOR_ALL.to_le_bytes(),
		&[0; 8],
		&[family, kind, 0, 0],
		&state_set.to_le_bytes(),
		&port.to_be_bytes(),
		&[0; REST_LENGTH],
	]
	.concat()
}
