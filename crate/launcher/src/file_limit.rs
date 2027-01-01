use std::ffi::{OsStr, OsString};
use std::sync::OnceLock;

use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

const MOST: u64 = 0x0001_0000;
static RAISED: OnceLock<FileLimit> = OnceLock::new();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FileLimit {
	pub command: u64,
	pub own: u64,
}

impl FileLimit {
	fn found() -> Self {
		let found = getrlimit(Resource::Nofile);
		let command = found.current.unwrap_or(u64::MAX);
		let wanted = found.maximum.unwrap_or(MOST).min(MOST);
		let is_raised = wanted > command && is_set(wanted, found.maximum);
		Self {
			command,
			own: if is_raised { wanted } else { command },
		}
	}

	pub fn give_back(self) {
		lower_to(&self.word());
	}

	#[must_use]
	pub fn raised() -> Self {
		*RAISED.get_or_init(Self::found)
	}

	#[must_use]
	pub fn word(&self) -> OsString {
		OsString::from(self.command.to_string())
	}
}

fn is_set(current: u64, maximum: Option<u64>) -> bool {
	let limit = Rlimit {
		current: Some(current),
		maximum,
	};
	setrlimit(Resource::Nofile, limit).is_ok()
}

pub(crate) fn lower_to(word: &OsStr) {
	let known = word.to_str().and_then(|text| text.parse::<u64>().ok());
	let found = getrlimit(Resource::Nofile);
	let lower = known.filter(|limit| found.current.is_none_or(|now| now > *limit));
	let _is_lowered = lower.is_some_and(|wanted| is_set(wanted, found.maximum));
}
