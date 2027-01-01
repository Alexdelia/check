use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::thread::Builder;

use rustix::event::{PollFd, PollFlags, Timespec, poll};

use crate::watch::bell::Bell;
use crate::watch::start_rule::{ProgramStart, StartRule};

pub(crate) struct RuleDesk {
	has_failed: AtomicBool,
	patience: Timespec,
	rule: StartRule,
}

#[derive(Clone, Debug)]
pub(crate) struct AskedStart {
	pub argument_list: Vec<OsString>,
	pub parent: u32,
	pub process: u32,
}

struct RingAtTheEnd(Arc<Bell>);

impl Debug for RuleDesk {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("RuleDesk")
			.field("has_failed", &self.has_failed)
			.finish_non_exhaustive()
	}
}

impl Drop for RingAtTheEnd {
	fn drop(&mut self) {
		self.0.ring();
	}
}

impl RuleDesk {
	pub(crate) fn answer(&self, start: AskedStart) -> Option<bool> {
		if self.has_failed.load(Ordering::Acquire) {
			return None;
		}
		let answer = self.asked(start).ok().flatten();
		if answer.is_none() {
			self.has_failed.store(true, Ordering::Release);
		}
		answer
	}

	fn asked(&self, start: AskedStart) -> io::Result<Option<bool>> {
		let rule = Arc::clone(&self.rule);
		let bell = Arc::new(Bell::new()?);
		let (sender, receiver) = channel();
		let ring = RingAtTheEnd(Arc::clone(&bell));
		drop(Builder::new().name("rule".to_owned()).spawn(move || {
			let _ring = ring;
			let answer = rule(&ProgramStart {
				argument_list: &start.argument_list,
				parent: start.parent,
				process: start.process,
			});
			let _: Option<()> = sender.send(answer).ok();
		})?);
		let mut waited = [PollFd::new(&*bell, PollFlags::IN)];
		let _: Option<usize> = poll(&mut waited, Some(&self.patience)).ok();
		Ok(receiver.try_recv().ok())
	}

	pub(crate) fn new(rule: StartRule, patience: Timespec) -> Self {
		Self {
			has_failed: AtomicBool::new(false),
			patience,
			rule,
		}
	}
}
