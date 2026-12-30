use std::net::{Ipv4Addr, Ipv6Addr};

const HARMLESS_FAMILY_LIST: [u16; 3] = [0, 16, 38];
const INTERNET: u16 = 2;
const INTERNET_6: u16 = 10;
const UNIX: u16 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Address {
	Abstract(Vec<u8>),
	File(Vec<u8>),
	Internet(String),
	Local,
}

impl Address {
	pub(crate) fn of(byte_list: &[u8]) -> Self {
		let Some((family, rest)) = byte_list.split_first_chunk() else {
			return Self::Local;
		};
		match u16::from_le_bytes(*family) {
			UNIX => unix(rest),
			known if HARMLESS_FAMILY_LIST.contains(&known) => Self::Local,
			known => Self::Internet(
				internet(known, rest).unwrap_or_else(|| format!("address family {known}")),
			),
		}
	}
}

fn internet(family: u16, rest: &[u8]) -> Option<String> {
	let (port_list, after) = rest.split_first_chunk()?;
	let port = u16::from_be_bytes(*port_list);
	match family {
		INTERNET => {
			let host = Ipv4Addr::from(*after.first_chunk::<4>()?);
			Some(format!("{host}:{port}"))
		}
		INTERNET_6 => {
			let host = Ipv6Addr::from(*after.get(4..)?.first_chunk::<16>()?);
			Some(format!("[{host}]:{port}"))
		}
		_ => None,
	}
}

fn unix(name: &[u8]) -> Address {
	match name.split_first() {
		None => Address::Local,
		Some((0, abstract_name)) => Address::Abstract([b"@", abstract_name].concat()),
		Some(_) => Address::File(
			name.split(|byte| *byte == 0)
				.next()
				.unwrap_or_default()
				.to_vec(),
		),
	}
}
