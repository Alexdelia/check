use std::ffi::OsString;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use launcher::Reason;

use crate::watch::bell::Bell;
use crate::watch::ending::Ending;
use crate::watch::halt::Halt;
use crate::watch::report::Report;
use crate::watch::session_set::SessionSet;
use crate::watch::visit::Tidings;

#[derive(Debug)]
pub struct Supervised {
	bell: Arc<Bell>,
	ending: Ending,
	halt: Halt,
	is_seen: bool,
	receiver: Receiver<Tidings>,
	report: Option<Report>,
	session_set: SessionSet,
	unit: u64,
	word_list: Vec<OsString>,
}

impl Supervised {
	#[must_use]
	pub fn ending(&self) -> Ending {
		self.ending.clone()
	}

	#[must_use]
	pub fn halt(&self) -> Halt {
		self.halt.clone()
	}

	#[must_use]
	pub fn has_arrived(&self) -> bool {
		self.session_set.is_known()
	}

	pub fn left_after_the_command(&mut self) -> Vec<u32> {
		match self.next() {
			Some(Tidings::Left(left_list)) => left_list,
			Some(Tidings::Report(report)) => {
				self.report = Some(*report);
				Vec::new()
			}
			Some(Tidings::Seen) => {
				self.is_seen = true;
				Vec::new()
			}
			None => Vec::new(),
		}
	}

	pub(crate) const fn new(
		bell: Arc<Bell>,
		ending: Ending,
		halt: Halt,
		receiver: Receiver<Tidings>,
		session_set: SessionSet,
		unit: u64,
		word_list: Vec<OsString>,
	) -> Self {
		Self {
			bell,
			ending,
			halt,
			is_seen: false,
			receiver,
			report: None,
			session_set,
			unit,
			word_list,
		}
	}

	fn next(&self) -> Option<Tidings> {
		self.bell.ring_for(self.unit);
		self.receiver.recv().ok()
	}

	#[must_use]
	pub fn report(mut self) -> Report {
		if let Some(report) = self.report.take() {
			return report;
		}
		loop {
			match self.next() {
				Some(Tidings::Left(_) | Tidings::Seen) => {}
				Some(Tidings::Report(report)) => return *report,
				None => return Report::not_traced(Reason::Gone, None),
			}
		}
	}

	pub fn see_everything(&mut self) {
		while !self.is_seen && self.report.is_none() {
			match self.next() {
				Some(Tidings::Left(_)) => {}
				Some(Tidings::Report(report)) => self.report = Some(*report),
				Some(Tidings::Seen) | None => self.is_seen = true,
			}
		}
	}

	#[must_use]
	pub fn session_list(&self) -> Vec<u32> {
		self.session_set.list()
	}

	#[must_use]
	pub fn word_list(&self) -> &[OsString] {
		&self.word_list
	}
}
