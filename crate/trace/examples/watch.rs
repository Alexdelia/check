use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;

use capture::{Call, Capture as _, System};
use launcher::{LAUNCHER, WatchStep, launcher_argument_list};
use tempfile::TempDir;
use trace::{Journal, KEPT_FILE_COUNT, Supervisor};

const HERE: &str = ".";
const TOLD: &str = "told";

fn main() -> io::Result<()> {
	let argument_list: Vec<OsString> = env::args_os().collect();
	if let Some(launch) = LAUNCHER.enter(&argument_list) {
		let ended = launch.become_command_after(WatchStep::default());
		return Err(io::Error::other(format!("{end:?}", end = ended.end)));
	}
	let folder = TempDir::new()?;
	let supervisor = Supervisor::open(folder.path(), KEPT_FILE_COUNT)?;
	let supervised = supervisor.expect(&Journal::default());
	let call = Call::new(env::current_exe()?, Path::new(HERE))
		.argument_list(launcher_argument_list(supervised.word_list()))
		.argument_list(argument_list.into_iter().skip(1));
	let captured = System.run(&call)?;
	let report = supervised.report();
	let told = report.trace.map_or_else(
		|reason| reason.to_string(),
		|()| format!("watched {list:?}", list = report.changed_list),
	);
	fs::write(TOLD, told)?;
	if captured.passed() {
		Ok(())
	} else {
		Err(io::Error::other(captured.error_text()))
	}
}
