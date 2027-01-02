use std::io;
use std::net::{IpAddr, SocketAddr};

use crate::watch::port_question::asked_holder_list;
use crate::watch::port_table::read_holder_list;
use crate::watch::protocol::Protocol;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PortHolder {
	pub address: IpAddr,
	pub socket: u64,
}

impl PortHolder {
	pub(crate) fn may_answer(&self, wanted: IpAddr) -> bool {
		let own = self.address.to_canonical();
		if wanted.is_unspecified() || own == wanted {
			return true;
		}
		own.is_unspecified() && (own.is_ipv6() || wanted.is_ipv4())
	}
}

pub(crate) fn holder_list(protocol: Protocol, port: u16) -> io::Result<Vec<PortHolder>> {
	asked_holder_list(protocol, port).or_else(|_| read_holder_list(protocol, port))
}

pub(crate) const fn is_of_this_machine(address: SocketAddr) -> bool {
	let known = address.ip().to_canonical();
	known.is_loopback() || known.is_unspecified()
}
