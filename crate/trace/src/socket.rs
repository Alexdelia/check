use std::borrow::Cow;

use crate::argument::ArgumentKind;
use crate::call::Call;
use crate::cursor::Cursor;

const FAMILY: &[u8] = b"sa_family=";
const HARMLESS_LIST: [&[u8]; 6] = [
	b"/dev/log",
	b"/run/nscd/socket",
	b"/run/systemd/journal/dev-log",
	b"/run/systemd/journal/socket",
	b"/run/systemd/journal/stdout",
	b"/var/run/nscd/socket",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Address {
	Abstract(Vec<u8>),
	File(Vec<u8>),
	Internet(String),
	Local,
}

impl Address {
	pub(crate) fn of(call: &Call<'_>) -> Option<Self> {
		call.argument_list
			.iter()
			.filter(|argument| argument.kind == ArgumentKind::Other)
			.find_map(|argument| Self::parse(&argument.value))
	}

	fn parse(text: &[u8]) -> Option<Self> {
		let family = Cursor::new(after(text, FAMILY)?).word();
		match family {
			b"AF_NETLINK" | b"AF_UNSPEC" => Some(Self::Local),
			b"AF_UNIX" => Some(unix(text)),
			b"AF_INET" => Some(Self::Internet(internet(text, b"inet_addr(").map_or_else(
				|| lossy(text),
				|host| format!("{host}:{port}", port = port(text)),
			))),
			b"AF_INET6" => Some(Self::Internet(
				internet(text, b"inet_pton(AF_INET6, ").map_or_else(
					|| lossy(text),
					|host| format!("[{host}]:{port}", port = port(text)),
				),
			)),
			_ => Some(Self::Internet(lossy(text))),
		}
	}
}

fn after<'text>(text: &'text [u8], needle: &[u8]) -> Option<&'text [u8]> {
	let at = text
		.windows(needle.len())
		.position(|window| window == needle)?;
	text.get(at.saturating_add(needle.len())..)
}

fn internet(text: &[u8], before: &[u8]) -> Option<String> {
	quoted(after(text, before)?).map(|host| lossy(&host))
}

pub(crate) fn is_harmless(name: &[u8]) -> bool {
	HARMLESS_LIST.contains(&name)
}

fn lossy(text: &[u8]) -> String {
	String::from_utf8_lossy(text).into_owned()
}

fn port(text: &[u8]) -> String {
	after(text, b"_port=htons(").map_or_else(String::new, |rest| lossy(Cursor::new(rest).word()))
}

fn quoted(text: &[u8]) -> Option<Cow<'_, [u8]>> {
	let mut cursor = Cursor::new(text);
	cursor.take(b"\"").then(|| cursor.escaped(b'"')).flatten()
}

fn unix(text: &[u8]) -> Address {
	let Some(name) = after(text, b"sun_path=") else {
		return Address::Local;
	};
	let value = quoted(name.strip_prefix(b"@").unwrap_or(name)).unwrap_or_default();
	if name.starts_with(b"@") {
		Address::Abstract([b"@", value.as_ref()].concat())
	} else {
		Address::File(value.into_owned())
	}
}
