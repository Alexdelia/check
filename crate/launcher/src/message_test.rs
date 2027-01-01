use crate::known_session::KnownSession;
use crate::message::{Hello, Message};

#[test]
fn message_comes_back_as_it_was_sent() {
	let hello = Hello {
		is_restricted: true,
		sample: 0x7fff_1234_5678_9abc,
		unit: u64::MAX,
	};
	for message in [
		Message::Again,
		Message::Ended,
		Message::Go(false),
		Message::Go(true),
		Message::Guard,
		Message::Hello(hello),
		Message::Hello(Hello {
			is_restricted: false,
			..hello
		}),
		Message::Installed { holds_calls: false },
		Message::Installed { holds_calls: true },
		Message::NotInstalled(16),
		Message::NotStarted(-2),
		Message::Session(KnownSession {
			number: 7,
			start: u64::MAX,
		}),
		Message::Stay,
		Message::Thanks,
	] {
		assert_eq!(Message::of(&message.text()), Some(message));
	}
}

#[test]
fn cut_or_unknown_text_is_no_message() {
	for text in [
		b"".as_slice(),
		b"?",
		b"d\x01\x00\x00\x00",
		b"g",
		b"h",
		b"i",
		b"h\x01\x00\x00",
		b"n",
		b"s\x01",
		b"s\x01\x00\x00\x00\x00",
	] {
		assert_eq!(Message::of(text), None, "{text:?}");
	}
}
