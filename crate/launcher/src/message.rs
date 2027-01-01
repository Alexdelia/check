use crate::known_session::KnownSession;

const AGAIN: u8 = b'a';
const ENDED: u8 = b'e';
const GO: u8 = b'g';
const GUARD: u8 = b'w';
const HELLO: u8 = b'h';
const INSTALLED: u8 = b'i';
const NOT_INSTALLED: u8 = b'n';
const NOT_STARTED: u8 = b's';
const SESSION: u8 = b'd';
const STAY: u8 = b'o';
const THANKS: u8 = b't';

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hello {
	pub is_restricted: bool,
	pub sample: u64,
	pub unit: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Message {
	Again,
	Ended,
	Go(bool),
	Guard,
	Hello(Hello),
	Installed { holds_calls: bool },
	NotInstalled(i32),
	NotStarted(i32),
	Session(KnownSession),
	Stay,
	Thanks,
}

impl Hello {
	fn of(text: &[u8]) -> Option<Self> {
		let (is_restricted, number_list) = text.split_first()?;
		let (sample, unit) = number_list.split_first_chunk()?;
		Some(Self {
			is_restricted: *is_restricted != 0,
			sample: u64::from_le_bytes(*sample),
			unit: u64::from_le_bytes(unit.try_into().ok()?),
		})
	}
}

impl Message {
	pub(crate) fn of(text: &[u8]) -> Option<Self> {
		let (kind, rest) = text.split_first()?;
		let error = || rest.try_into().ok().map(i32::from_le_bytes);
		match *kind {
			AGAIN => Some(Self::Again),
			ENDED => Some(Self::Ended),
			GO => rest.first().map(|needs| Self::Go(*needs != 0)),
			GUARD => Some(Self::Guard),
			HELLO => Hello::of(rest).map(Self::Hello),
			INSTALLED => rest.first().map(|holds| Self::Installed {
				holds_calls: *holds != 0,
			}),
			NOT_INSTALLED => error().map(Self::NotInstalled),
			NOT_STARTED => error().map(Self::NotStarted),
			SESSION => session_of(rest).map(Self::Session),
			STAY => Some(Self::Stay),
			THANKS => Some(Self::Thanks),
			_ => None,
		}
	}

	pub(crate) fn text(self) -> Vec<u8> {
		match self {
			Self::Again => vec![AGAIN],
			Self::Ended => vec![ENDED],
			Self::Go(needs_guard) => vec![GO, u8::from(needs_guard)],
			Self::Guard => vec![GUARD],
			Self::Hello(hello) => [
				[HELLO, u8::from(hello.is_restricted)].as_slice(),
				&hello.sample.to_le_bytes(),
				&hello.unit.to_le_bytes(),
			]
			.concat(),
			Self::Installed { holds_calls } => vec![INSTALLED, u8::from(holds_calls)],
			Self::NotInstalled(error) => with_error(NOT_INSTALLED, error),
			Self::NotStarted(error) => with_error(NOT_STARTED, error),
			Self::Session(session) => [
				[SESSION].as_slice(),
				&session.number.to_le_bytes(),
				&session.start.to_le_bytes(),
			]
			.concat(),
			Self::Stay => vec![STAY],
			Self::Thanks => vec![THANKS],
		}
	}
}

fn session_of(text: &[u8]) -> Option<KnownSession> {
	let (number, start) = text.split_first_chunk()?;
	Some(KnownSession {
		number: u32::from_le_bytes(*number),
		start: u64::from_le_bytes(start.try_into().ok()?),
	})
}

fn with_error(kind: u8, error: i32) -> Vec<u8> {
	[[kind].as_slice(), &error.to_le_bytes()].concat()
}
