use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt as _;

use rustix::process::{Pid, Signal, kill_process};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ended {
	pub name: OsString,
	pub process: u32,
}

pub(crate) fn ended(process: u32) -> Option<Ended> {
	let mut name = fs::read(format!("/proc/{process}/comm")).ok()?;
	let _line_end: Option<u8> = name.pop_if(|last| *last == b'\n');
	let pid = Pid::from_raw(process.cast_signed())?;
	kill_process(pid, Signal::KILL).ok()?;
	Some(Ended {
		name: OsString::from_vec(name),
		process,
	})
}
