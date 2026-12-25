use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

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

pub(crate) struct IsolatedCapture {
	pub home: PathBuf,
}

impl Capture for IsolatedCapture {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		if call.inherits_env() {
			System.run(&isolated(call, &self.home))
		} else {
			System.run(call)
		}
	}
}

fn isolated(call: &Call, home: &Path) -> Call {
	let argv: Vec<&OsStr> = call.argv();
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
