use std::ffi::{OsStr, OsString};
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
	("GIT_CONFIG_GLOBAL", "/dev/null"),
	("GIT_CONFIG_NOSYSTEM", "1"),
];

type Action = Box<dyn FnOnce() + Send>;

pub(crate) struct IsolatedCapture {
	call_list: Mutex<Vec<Vec<OsString>>>,
	home: PathBuf,
	hook: Mutex<Option<(&'static str, Action)>>,
}

impl IsolatedCapture {
	pub(crate) fn after(&self, word: &'static str, action: Action) {
		drop(
			self.hook
				.lock()
				.unwrap_or_else(PoisonError::into_inner)
				.replace((word, action)),
		);
	}

	pub(crate) fn count(&self, word: &str) -> usize {
		self.call_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.iter()
			.filter(|argv| argv.iter().any(|argument| argument == word))
			.count()
	}

	pub(crate) fn new(home: PathBuf) -> Self {
		Self {
			call_list: Mutex::default(),
			home,
			hook: Mutex::default(),
		}
	}

	fn run_hook(&self, call: &Call) {
		let found = self
			.hook
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.take_if(|(word, _)| call.argv().contains(&OsStr::new(*word)));
		if let Some((_, action)) = found {
			action();
		}
	}
}

impl Capture for IsolatedCapture {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		self.call_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.push(call.argv().into_iter().map(OsStr::to_owned).collect());
		let captured = if call.inherits_env() {
			System.run(&isolated(call, &self.home))
		} else {
			System.run(call)
		};
		self.run_hook(call);
		captured
	}
}

fn isolated(call: &Call, home: &PathBuf) -> Call {
	let argv = call.argv();
	let bare = Call::new(argv[0], call.directory())
		.argument_list(argv.iter().skip(1))
		.with_stdin(call.stdin())
		.env("HOME", home)
		.env("XDG_CONFIG_HOME", home.join("config"));
	let identified = IDENTITY_LIST
		.into_iter()
		.fold(bare, |named, (name, value)| named.env(name, value));
	call.env_list()
		.iter()
		.fold(identified, |wired, setting| match setting.value.as_ref() {
			Some(value) => wired.env(&setting.name, value),
			None => wired.env_remove(&setting.name),
		})
}
