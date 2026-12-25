use std::env;
use std::ffi::OsString;
use std::io;

use capture::replaced_by;
use rust::target_runner_call;

fn main() -> io::Result<()> {
	let argument_list: Vec<OsString> = env::args_os().skip(1).collect();
	let call = target_runner_call(&argument_list, &|name| env::var_os(name))
		.ok_or_else(|| io::Error::other("no program to run"))?;
	Err(replaced_by(&call))
}
