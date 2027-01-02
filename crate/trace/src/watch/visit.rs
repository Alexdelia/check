use std::io::{self, ErrorKind};
use std::os::fd::{BorrowedFd, OwnedFd};
use std::sync::mpsc::Sender;

use launcher::{Guest, Hello, News, Reason};
use listener::Listener;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{Pid, PidfdFlags, pidfd_open};

use crate::watch::allowance::Allowance;
use crate::watch::book::Book;
use crate::watch::cut::Division;
use crate::watch::cutter::Cutter;
use crate::watch::desk::Desk;
use crate::watch::ending::Ending;
use crate::watch::guard_post::GuardPost;
use crate::watch::halt::Halt;
use crate::watch::journal::Journal;
use crate::watch::memory::Memory;
use crate::watch::report::Report;
use crate::watch::session_set::SessionSet;
use crate::watch::watcher::Watcher;

const PAUSE: Timespec = Timespec {
	tv_nsec: 10_000_000,
	tv_sec: 0,
};

#[derive(Debug)]
pub(crate) struct Expected {
	pub division: Division,
	pub ending: Ending,
	pub halt: Halt,
	pub journal: Journal,
	pub sender: Sender<Tidings>,
	pub session_set: SessionSet,
}

#[derive(Debug)]
pub(crate) enum Tidings {
	Left(Vec<u32>),
	Report(Box<Report>),
	Seen,
}

#[derive(Debug)]
pub(crate) struct Visit<'run> {
	pub allowance: &'run Allowance,
	pub expected: Expected,
	pub guard_post: &'run GuardPost,
	pub guest: Guest,
	pub hello: Hello,
	pub process: Pid,
	pub stop: BorrowedFd<'run>,
}

impl Visit<'_> {
	fn is_readable(&self) -> bool {
		Memory::new(self.allowance.clone())
			.read(
				self.process.as_raw_pid().cast_unsigned(),
				self.hello.sample,
				1,
			)
			.is_ok_and(|found| !found.is_empty())
	}

	fn listener_news(&mut self) -> io::Result<News> {
		loop {
			let news = self.news()?;
			if !matches!(news, News::NotArrived) {
				return Ok(news);
			}
			let mut stop = [PollFd::from_borrowed_fd(self.stop, PollFlags::IN)];
			let _: Option<usize> = poll(&mut stop, Some(&PAUSE)).ok();
			self.guest.ask_again()?;
		}
	}

	fn news(&mut self) -> io::Result<News> {
		let mut waited = [
			PollFd::new(&self.guest, PollFlags::IN),
			PollFd::from_borrowed_fd(self.stop, PollFlags::IN),
		];
		while poll(&mut waited, None).is_err_and(|error| error.kind() == ErrorKind::Interrupted) {}
		let [_, stop] = &waited;
		if stop.revents().is_empty() {
			Ok(self.guest.news())
		} else {
			Err(ErrorKind::Interrupted.into())
		}
	}

	fn not_let_in(self, reason: Reason) {
		drop(self.guest.send_away());
		self.not_traced(reason);
	}

	fn not_started(&mut self) -> Option<io::Error> {
		match self.news() {
			Ok(News::NotStarted(error)) => Some(error),
			_ => None,
		}
	}

	fn not_traced(mut self, reason: Reason) {
		let not_started = self.not_started();
		self.tell(Tidings::Report(Box::new(Report::not_traced(
			reason,
			not_started,
		))));
	}

	pub(crate) fn run(mut self) {
		if !self.is_readable() {
			return self.not_let_in(Reason::Memory);
		}
		let command = match pidfd_open(self.process, PidfdFlags::empty()) {
			Ok(command) => command,
			Err(error) => return self.not_let_in(Reason::System(error.raw_os_error())),
		};
		if self
			.guest
			.reserve()
			.and_then(|()| self.guest.let_in(self.guard_post.calls_for_guard()))
			.is_err()
		{
			return self.not_let_in(Reason::Gone);
		}
		let (reason, not_started) = match self.listener_news() {
			Ok(News::Watched(listener)) => return self.watched(listener, &command),
			Ok(News::NotInstalled(reason)) => (reason, self.not_started()),
			Ok(News::NotStarted(error)) => (Reason::Gone, Some(error)),
			Ok(News::NotArrived | News::Started) | Err(_) => (Reason::Gone, None),
		};
		let report = Report::not_traced(reason, not_started);
		self.tell(Tidings::Report(Box::new(if self.hello.is_restricted {
			report
		} else {
			report.without_privilege()
		})));
	}

	fn tell(&self, tidings: Tidings) {
		let _: Option<()> = self.expected.sender.send(tidings).ok();
	}

	fn watched(mut self, listener: Listener, command: &OwnedFd) {
		self.guard_post.entrust(&listener);
		let _: Option<()> = self.guest.thank().ok();
		let number = self.process.as_raw_pid().cast_unsigned();
		let division = &self.expected.division;
		let cutter = Cutter::new(division);
		let book = Book::new(
			number,
			self.hello.is_restricted,
			division,
			self.expected.halt.clone(),
			self.expected.journal.clone(),
			self.expected.session_set.clone(),
		);
		let desk = Desk::new(listener, self.expected.ending.clone(), book, cutter);
		let watcher = Watcher::new(desk, self.stop, self.allowance.clone());
		watcher.run(command, &self.guest, |left_list| {
			self.tell(Tidings::Left(left_list));
		});
		self.tell(Tidings::Seen);
		let notes = watcher.into_notes();
		let not_started = self.not_started();
		self.tell(Tidings::Report(Box::new(Report {
			after_mark: notes.after_mark,
			at_work_list: notes.at_work_list,
			call_count: notes.call_count,
			changed_list: notes.changed_list,
			ended_list: notes.ended_list,
			not_started,
			part_list: notes.part_list,
			trace: Ok(()),
		})));
	}
}
