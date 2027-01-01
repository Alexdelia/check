use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::iter;
use std::path::Path;
use std::thread;

use capture::{Call, Capture as _, System};
use launcher::{LAUNCHER, WatchStep, launcher_argument_list};
use tempfile::TempDir;
use trace::{Journal, KEPT_FILE_COUNT, Supervisor};

const HERE: &str = ".";
const LAST_TO_CLOSE: &str = "\n";
const WAIT_UNTIL_NOTHING_IS_LEFT: &str = "read -r -d '' _; echo >started; until [ -e exhausted ] || ((SECONDS >= 30)); do sleep 0.01; done; exec \"$@\"";

fn hold_all() -> Vec<File> {
	iter::repeat_with(|| File::open(HERE))
		.map_while(Result::ok)
		.collect()
}

fn main() -> io::Result<()> {
	let argument_list: Vec<OsString> = env::args_os().collect();
	if let Some(launch) = LAUNCHER.enter(&argument_list) {
		let ended = launch.become_command_after(WatchStep::default());
		return Err(io::Error::other(format!("{end:?}", end = ended.end)));
	}
	let folder = TempDir::new()?;
	let supervisor = Supervisor::open(folder.path(), KEPT_FILE_COUNT)?;
	let supervised = supervisor.expect(&Journal::default());
	let call = Call::new("bash", Path::new(HERE))
		.argument_list(["-c", WAIT_UNTIL_NOTHING_IS_LEFT, "shell"])
		.argument(env::current_exe()?)
		.argument_list(launcher_argument_list(supervised.word_list()))
		.argument_list(argument_list.into_iter().skip(1))
		.with_stdin(LAST_TO_CLOSE);
	let running = thread::spawn(move || System.run(&call));
	while !Path::new("started").exists() {
		thread::yield_now();
	}
	let mut held_list = hold_all();
	drop(held_list.pop());
	fs::write("exhausted", "")?;
	held_list.extend(hold_all());
	let ended = running
		.join()
		.unwrap_or_else(|_panic| Err(io::Error::other("a thread panicked")))?;
	drop(held_list);
	let is_traced = supervised.report().trace.is_ok();
	if ended.passed() && !is_traced {
		Ok(())
	} else {
		Err(io::Error::other(ended.error_text()))
	}
}
