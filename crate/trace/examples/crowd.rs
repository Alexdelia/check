use std::env;
use std::ffi::OsString;
use std::io;
use std::iter;
use std::path::Path;
use std::thread;

use capture::{Call, Capture as _, System};
use launcher::launch;
use tempfile::TempDir;
use trace::Supervisor;

const AT_ONCE: usize = 32;
const HERE: &str = ".";

fn ended(supervisor: &Supervisor, word_list: &[OsString]) -> io::Result<()> {
	loop {
		let supervised = supervisor.expect(false);
		let call = Call::new(env::current_exe()?, Path::new(HERE))
			.argument_list(supervised.word_list().to_vec())
			.argument_list(word_list);
		match System.run(&call) {
			Ok(captured) if captured.passed() => return Ok(()),
			Ok(captured) => return Err(io::Error::other(captured.error_text())),
			Err(_) => thread::yield_now(),
		}
	}
}

fn main() -> io::Result<()> {
	let argument_list: Vec<OsString> = env::args_os().collect();
	if let Some(ended) = launch(&argument_list) {
		return Err(ended.error);
	}
	let folder = TempDir::new()?;
	let supervisor = Supervisor::open(folder.path())?;
	let word_list: Vec<OsString> = argument_list.into_iter().skip(1).collect();
	thread::scope(|scope| {
		let running_list: Vec<_> =
			iter::repeat_with(|| scope.spawn(|| ended(&supervisor, &word_list)))
				.take(AT_ONCE)
				.collect();
		running_list.into_iter().try_for_each(|running| {
			running
				.join()
				.unwrap_or_else(|_panic| Err(io::Error::other("a thread panicked")))
		})
	})
}
