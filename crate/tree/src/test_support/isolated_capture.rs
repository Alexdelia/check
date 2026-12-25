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
	("GIT_CONFIG_GLOBAL", "/dev/null"),
];

#[derive(Debug)]
pub(crate) struct IsolatedCapture {
	call_list: Mutex<Vec<Call>>,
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
			home,
			inherited_list: Vec::new(),
		}
	}
}

impl Capture for IsolatedCapture {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		self.call_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.push(call.clone());
		let argv = call.argv();
		let bare = Call::new(argv[0], call.directory())
			.argument_list(argv.iter().skip(1))
			.with_stdin(call.stdin())
			.env("HOME", &self.home)
			.env("XDG_CONFIG_HOME", self.home.join("config"));
		let isolated = IDENTITY_LIST
			.into_iter()
			.fold(bare, |isolated, (name, value)| isolated.env(name, value));
		let inheriting = self
			.inherited_list
			.iter()
			.fold(isolated, |inheriting, variable| {
				inheriting.env(&variable.0, &variable.1)
			});
		System.run(&call.env_list().iter().fold(inheriting, |wired, setting| {
			match setting.value.as_ref() {
				Some(value) => wired.env(&setting.name, value),
				None => wired.env_remove(&setting.name),
			}
		}))
	}
}
