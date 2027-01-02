use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::first_use::FirstUse;
use crate::run_log::RunLog;
use crate::trace_text::Trace;
use crate::watch::finding::Finding;

#[derive(Clone, Debug, Default)]
pub struct Journal(Arc<Mutex<Page>>);

#[derive(Debug, Default)]
pub(crate) struct Page {
	pub line: u64,
	pub run_log: RunLog,
}

impl Journal {
	pub(crate) fn page(&self) -> MutexGuard<'_, Page> {
		self.0.lock().unwrap_or_else(PoisonError::into_inner)
	}

	#[must_use]
	pub fn take_trace(&self) -> Trace {
		mem::take(&mut self.page().run_log).into_trace()
	}
}

impl Page {
	pub(crate) fn apply(&mut self, finding: Finding, line: u64) {
		match finding {
			Finding::Done(action) => self.run_log.done(action, line),
			Finding::Folder(folder) => self.run_log.know_folder(&folder),
			Finding::Listing(folder, found) => self.run_log.first_listed(folder, found, line),
			Finding::Named(path, first) => self.run_log.first_used(path, first, line),
			Finding::OtherView(name) => self.run_log.unseen(Finding::unseen_behind(name)),
			Finding::Seen(path, stamp) => {
				self.run_log
					.first_used(path, FirstUse::of_file(stamp), line);
			}
			Finding::Socket { is_own, name } => self.run_log.name_socket(is_own, name),
			Finding::TestCall(call) => self.run_log.started_test(call),
			Finding::Unseen(unseen) => self.run_log.unseen(unseen),
			Finding::Adopter
			| Finding::Changed(_)
			| Finding::Counted(_)
			| Finding::Document(_)
			| Finding::Doubt(_)
			| Finding::HandedOver(..)
			| Finding::Listed(_)
			| Finding::NewSession(_) => {}
		}
	}

	pub(crate) const fn next_line(&mut self) -> u64 {
		self.line = self.line.saturating_add(1);
		self.line
	}
}
