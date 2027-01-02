#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Protocol {
	Datagram,
	Stream,
}

impl Protocol {
	pub(crate) const EVERY: [Self; 2] = [Self::Datagram, Self::Stream];

	pub(crate) fn named(name: &[u8]) -> Option<Self> {
		match name.split(|byte| *byte == 0).next()? {
			b"MPTCP" | b"MPTCPv6" | b"TCP" | b"TCPv6" => Some(Self::Stream),
			b"UDP" | b"UDPv6" => Some(Self::Datagram),
			_ => None,
		}
	}
}
