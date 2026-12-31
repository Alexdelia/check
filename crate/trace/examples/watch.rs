use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;

use capture::{Call, Capture as _, System};
use launcher::launch;
use tempfile::TempDir;
use trace::Supervisor;

const HERE: &str = ".";
const TOLD: &str = "told";

fn main() -> io::Result<()> {
	let argument_list: Vec<OsString> = env::args_os().collect();
	if let Some(ended) = launch(&argument_list) {
		return Err(ended.error);
	}
	let folder = TempDir::new()?;
	let supervisor = Supervisor::open(folder.path())?;
	let supervised = supervisor.expect(false);
	let call = Call::new(env::current_exe()?, Path::new(HERE))
		.argument_list(supervised.word_list().to_vec())
		.argument_list(argument_list.into_iter().skip(1));
	let captured = System.run(&call)?;
	let report = supervised.report();
	let told = report.trace.map_or_else(
		|reason| reason.to_string(),
		|_| format!("watched {list:?}", list = report.changed_list),
	);
	fs::write(TOLD, told)?;
	if captured.passed() {
		Ok(())
	} else {
		Err(io::Error::other(captured.error_text()))
	}
}
