use std::env;
use std::ffi::OsString;
use std::io;

use launcher::launch;

fn main() -> io::Result<()> {
	let argument_list: Vec<OsString> = env::args_os().collect();
	match launch(&argument_list) {
		Some(ended) => Err(ended.error),
		None => Err(io::Error::other("no command to launch")),
	}
}
