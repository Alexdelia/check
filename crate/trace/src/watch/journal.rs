use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::run_log::RunLog;
use crate::trace_text::Trace;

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
	pub(crate) const fn next_line(&mut self) -> u64 {
		self.line = self.line.saturating_add(1);
		self.line
	}
}
