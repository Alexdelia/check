use std::io::{self, ErrorKind};
use std::os::fd::{AsFd as _, AsRawFd as _, OwnedFd};
use std::path::{Path, PathBuf};

use listener::{Listener, leave_behind};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{CWD, Mode, OFlags, openat};
use rustix::net::connect;
use rustix::process::{Pid, Signal, chdir, kill_process, setsid};

use crate::file_limit::FileLimit;
use crate::known_session::KnownSession;
use crate::letter_box::{Letter, LetterBox};
use crate::message::Message;
use crate::process_row::ProcessRow;

const FEW_SESSIONS: usize = 64;
const LONG_PAUSE: Timespec = Timespec {
	tv_nsec: 0,
	tv_sec: 1,
};
const NOW: Timespec = Timespec {
	tv_nsec: 0,
	tv_sec: 0,
};
const OFTEN: u32 = 100;
const PAUSE: Timespec = Timespec {
	tv_nsec: 10_000_000,
	tv_sec: 0,
};

#[derive(Debug, Default)]
struct Ward {
	listener_list: Vec<Listener>,
	session_list: Vec<KnownSession>,
}

impl Ward {
	fn add_session(&mut self, session: KnownSession) {
		if self.session_list.len() >= FEW_SESSIONS {
			let row_list = ProcessRow::all();
			self.session_list.retain(|known| !known.is_over(&row_list));
		}
		if !self.session_list.contains(&session) {
			self.session_list.push(session);
		}
	}

	fn caller_list(&self) -> Vec<u32> {
		self.listener_list
			.iter()
			.filter(|listener| is_told(listener, PollFlags::IN))
			.filter_map(|listener| listener.receive().ok())
			.map(|found| found.thread)
			.collect()
	}

	fn end_caller_list(&mut self) {
		for thread in self.caller_list() {
			if let Some(session) =
				ProcessRow::of(thread).and_then(|row| KnownSession::of(row.session))
			{
				self.add_session(session);
			}
			end(thread);
		}
	}

	fn end_everybody(&mut self) {
		let mut round_count: u32 = 0;
		loop {
			self.forget_ended();
			if self.listener_list.is_empty() {
				return;
			}
			let row_list = ProcessRow::all();
			for session in &self.session_list {
				for member in session.member_list(&row_list) {
					end(member.number);
				}
			}
			self.end_caller_list();
			round_count = round_count.saturating_add(1);
			let mut waited: Vec<PollFd<'_>> = self
				.listener_list
				.iter()
				.map(|listener| PollFd::new(listener, PollFlags::IN))
				.collect();
			let pause = if round_count < OFTEN {
				PAUSE
			} else {
				LONG_PAUSE
			};
			let _: Option<usize> = poll(&mut waited, Some(&pause)).ok();
		}
	}

	fn forget_ended(&mut self) {
		self.listener_list
			.retain(|listener| !is_told(listener, PollFlags::empty()));
	}

	fn keep(&mut self, letter: Letter) {
		match (letter.message, letter.descriptor) {
			(Message::Installed { holds_calls }, Some(descriptor)) => {
				self.listener_list
					.push(Listener::handed_over(descriptor, holds_calls));
			}
			(Message::Session(session), _) => self.add_session(session),
			_ => {}
		}
	}

	fn watch(&mut self, letter_box: &LetterBox) {
		loop {
			let mut waited = vec![PollFd::new(&letter_box.0, PollFlags::IN)];
			waited.extend(
				self.listener_list
					.iter()
					.map(|listener| PollFd::new(listener, PollFlags::empty())),
			);
			let _: Option<usize> = poll(&mut waited, None).ok();
			let has_letter = waited.first().is_some_and(|one| !one.revents().is_empty());
			self.forget_ended();
			if !has_letter {
				continue;
			}
			match letter_box.read() {
				Ok(Some(letter)) => self.keep(letter),
				Err(error) if error.kind() == ErrorKind::Interrupted => {}
				Ok(None) | Err(_) => return,
			}
		}
	}
}

fn end(process: u32) {
	if let Some(pid) = Pid::from_raw(process.cast_signed()) {
		let _: Option<()> = kill_process(pid, Signal::KILL).ok();
	}
}

fn is_told(listener: &Listener, wanted: PollFlags) -> bool {
	let mut asked = [PollFd::new(listener, wanted)];
	let _: Option<usize> = poll(&mut asked, Some(&NOW)).ok();
	asked.iter().any(|one| {
		if wanted.is_empty() {
			!one.revents().is_empty()
		} else {
			one.revents().contains(wanted)
		}
	})
}

pub(crate) fn leave_guard(folder: &Path) -> io::Result<()> {
	let door = openat(
		CWD,
		folder,
		OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
		Mode::empty(),
	)?;
	leave_behind(door.as_fd(), || stand_guard(&door))
}

fn stand_guard(door: &OwnedFd) {
	let _: Option<Pid> = setsid().ok();
	let _: Option<()> = chdir("/").ok();
	let _own_limit = FileLimit::raised();
	let folder = PathBuf::from(format!("/proc/self/fd/{number}", number = door.as_raw_fd()));
	let Ok(letter_box) =
		LetterBox::with_address(&folder, |socket, address| connect(socket, address))
	else {
		return;
	};
	if letter_box.send(Message::Guard).is_ok() {
		let mut ward = Ward::default();
		ward.watch(&letter_box);
		ward.end_everybody();
	}
}
