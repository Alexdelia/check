use std::fs;
use std::io;
use std::sync::mpsc::{Sender, channel};
use std::thread;

use listener::Listener;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::getpid;
use rustix::thread::{CapabilitySet, capabilities};

use crate::architecture::Architecture;
use crate::extent::Extent;
use crate::filtered::filtered;
use crate::reason::Reason;

const HIGHEST_SCOPE_OF_A_PARENT: u32 = 1;
const PATIENCE: Timespec = Timespec {
	tv_nsec: 0,
	tv_sec: 5,
};
const PTRACE_SCOPE: &str = "/proc/sys/kernel/yama/ptrace_scope";
const PTRACE_SCOPE_OF_NOBODY: u32 = 3;

pub fn probe() -> Result<(), Reason> {
	if Architecture::here().is_empty() {
		return Err(Reason::Processor);
	}
	if !is_own_process_folder() {
		return Err(Reason::NoProcessFolder);
	}
	let scope = fs::read_to_string(PTRACE_SCOPE).unwrap_or_default();
	refused_scope(&scope, may_trace_everybody()).map_or(Ok(()), Err)?;
	let (sender, receiver) = channel();
	let asker = thread::Builder::new()
		.spawn(move || asked(&sender))
		.map_err(|error| Reason::of_error(&error))?;
	let answered = receiver
		.recv()
		.map_err(io::Error::other)
		.and_then(|installed| installed)
		.and_then(|listener| answered(&listener).map(|()| listener));
	let was_told = asker.join().unwrap_or_default();
	let listener = answered.map_err(|error| Reason::of_error(&error))?;
	if was_told && has_hung_up(&listener) {
		Ok(())
	} else {
		Err(Reason::Kernel)
	}
}

fn answered(listener: &Listener) -> io::Result<()> {
	if !is_ready(listener, PollFlags::IN) {
		return Err(io::ErrorKind::TimedOut.into());
	}
	let found = listener.receive()?;
	listener.go_on(found.id)
}

fn asked(sender: &Sender<io::Result<Listener>>) -> bool {
	let installed = filtered(Extent::Usual);
	let is_filtered = installed.is_ok();
	sender.send(installed).is_ok() && is_filtered && fs::symlink_metadata("/").is_ok()
}

fn has_hung_up(listener: &Listener) -> bool {
	is_ready(listener, PollFlags::HUP)
}

fn is_own_process_folder() -> bool {
	let own = getpid().as_raw_nonzero().to_string();
	fs::read_link("/proc/self").is_ok_and(|name| name.as_os_str() == own.as_str())
}

fn is_ready(listener: &Listener, wanted: PollFlags) -> bool {
	let mut poll_list = [PollFd::new(listener, wanted)];
	let is_told = poll(&mut poll_list, Some(&PATIENCE)).is_ok();
	is_told && poll_list.iter().any(|one| one.revents().contains(wanted))
}

fn may_trace_everybody() -> bool {
	capabilities(None).is_ok_and(|known| known.effective.contains(CapabilitySet::SYS_PTRACE))
}

pub(crate) fn refused_scope(text: &str, may_trace_everybody: bool) -> Option<Reason> {
	let scope = text.trim().parse().unwrap_or_default();
	let is_enough = scope <= HIGHEST_SCOPE_OF_A_PARENT
		|| (may_trace_everybody && scope < PTRACE_SCOPE_OF_NOBODY);
	(!is_enough).then_some(Reason::PtraceScope(scope))
}
