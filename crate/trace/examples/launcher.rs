use std::env;
use std::ffi::OsString;
use std::io;

use launcher::{LAUNCHER, WatchStep};

fn main() -> io::Result<()> {
	let argument_list: Vec<OsString> = env::args_os().collect();
	let ended = LAUNCHER.enter(&argument_list).map_or_else(
		|| "no command to launch".to_owned(),
		|launch| {
			let ended = launch.become_command_after(WatchStep::default());
			format!("{end:?}", end = ended.end)
		},
	);
	Err(io::Error::other(ended))
}
