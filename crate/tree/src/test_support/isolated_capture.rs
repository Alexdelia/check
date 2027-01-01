use std::env;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use capture::{Call, Capture, Captured, System};

const IDENTITY_LIST: [(&str, &str); 8] = [
	("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z"),
	("GIT_AUTHOR_EMAIL", "author@example.invalid"),
	("GIT_AUTHOR_NAME", "author"),
	("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z"),
	("GIT_COMMITTER_EMAIL", "committer@example.invalid"),
	("GIT_COMMITTER_NAME", "committer"),
	("GIT_CONFIG_NOSYSTEM", "1"),
	(USER_CONFIG, "/dev/null"),
];

const SEARCH_PATH: &str = "PATH";
const USER_CONFIG: &str = "GIT_CONFIG_GLOBAL";

#[derive(Debug)]
pub(crate) struct IsolatedCapture {
	call_list: Mutex<Vec<Call>>,
	has_user_config: bool,
	home: PathBuf,
	inherited_list: Vec<(String, OsString)>,
}

impl IsolatedCapture {
	pub(crate) fn call_list(&self) -> Vec<Call> {
		self.call_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.clone()
	}

	pub(crate) fn inheriting<V>(mut self, name: &str, value: V) -> Self
	where
		V: Into<OsString>,
	{
		self.inherited_list.push((name.to_owned(), value.into()));
		self
	}

	pub(crate) const fn new(home: PathBuf) -> Self {
		Self {
			call_list: Mutex::new(Vec::new()),
			has_user_config: false,
			home,
			inherited_list: Vec::new(),
		}
	}

	pub(crate) fn variable(&self, name: &str) -> Option<OsString> {
		self.variable_list()
			.into_iter()
			.rev()
			.find_map(|(known, value)| (known == name).then_some(value))
			.or_else(|| env::var_os(name).filter(|_| name == SEARCH_PATH))
	}

	fn variable_list(&self) -> Vec<(String, OsString)> {
		let place_list = [
			("HOME", self.home.clone()),
			("XDG_CONFIG_HOME", self.home.join("config")),
		];
		IDENTITY_LIST
			.into_iter()
			.filter(|(name, _)| !(self.has_user_config && *name == USER_CONFIG))
			.map(|(name, value)| (name.to_owned(), OsString::from(value)))
			.chain(place_list.map(|(name, value)| (name.to_owned(), value.into_os_string())))
			.chain(self.inherited_list.iter().cloned())
			.collect()
	}

	pub(crate) const fn with_user_config(mut self) -> Self {
		self.has_user_config = true;
		self
	}
}

impl Capture for IsolatedCapture {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		self.call_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.push(call.clone());
		let argv = call.argv();
		let isolated = self.variable_list().into_iter().fold(
			Call::new(argv[0], call.directory())
				.argument_list(argv.iter().skip(1))
				.with_stdin(call.stdin()),
			|isolated, (name, value)| isolated.env(&name, value),
		);
		System.run(&call.env_list().iter().fold(isolated, |wired, setting| {
			match setting.value.as_ref() {
				Some(value) => wired.env(&setting.name, value),
				None => wired.env_remove(&setting.name),
			}
		}))
	}
}
