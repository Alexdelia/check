use std::io;
use std::time::Duration;

use jiff::Timestamp;
use trace::RecordedInput;

type Written = (i64, Option<String>, Option<RecordedInput>);

#[derive(Clone, Debug)]
pub(crate) enum Known {
	Promise(String),
	Trace(RecordedInput),
}

#[derive(Debug)]
pub(crate) struct StoredRecord {
	pub known: Known,
	pub made: Timestamp,
}

impl Known {
	pub(crate) const fn trace(&self) -> Option<&RecordedInput> {
		match self {
			Self::Promise(_) => None,
			Self::Trace(recorded) => Some(recorded),
		}
	}
}

impl StoredRecord {
	pub(crate) fn is_fresh(&self, limit: Option<Duration>, now: Timestamp) -> bool {
		limit.is_none_or(|known| {
			self.made
				.checked_add(known)
				.is_ok_and(|end| self.made <= now && now < end)
		})
	}

	pub(crate) fn read(byte_list: &[u8]) -> Option<Self> {
		let (second, promise, input): Written = serde_json::from_slice(byte_list).ok()?;
		let known = match (promise, input) {
			(Some(text), None) => Known::Promise(text),
			(None, Some(recorded)) => Known::Trace(recorded),
			_ => return None,
		};
		Some(Self {
			known,
			made: Timestamp::from_second(second).ok()?,
		})
	}

	pub(crate) fn text(self) -> io::Result<Vec<u8>> {
		let second = self.made.as_second();
		let written: Written = match self.known {
			Known::Promise(text) => (second, Some(text), None),
			Known::Trace(recorded) => (second, None, Some(recorded)),
		};
		Ok(serde_json::to_vec(&written)?)
	}
}
