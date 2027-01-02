use std::mem;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::run_log::RunLog;
use crate::trace_text::Trace;
use crate::watch::finding::Finding;
use crate::watch::write_guard::WriteGuard;

#[derive(Clone, Debug, Default)]
pub struct Journal {
	guard: Arc<WriteGuard>,
	page: Arc<Mutex<Page>>,
}

#[derive(Debug, Default)]
pub(crate) struct Page {
	pub denied: Option<PathBuf>,
	pub line: u64,
	pub run_log: RunLog,
}

impl Journal {
	#[must_use]
	pub fn denied_path(&self) -> Option<PathBuf> {
		self.page().denied.clone()
	}

	pub(crate) fn denies(&self, finding_list: &[Finding]) -> bool {
		let Some(path) = self.guard.denied(finding_list) else {
			return false;
		};
		let mut page = self.page();
		if page.denied.is_none() {
			page.denied = Some(path);
		}
		true
	}

	#[must_use]
	pub fn guarded_by(guard: WriteGuard) -> Self {
		Self {
			guard: Arc::new(guard),
			page: Arc::default(),
		}
	}

	pub(crate) fn page(&self) -> MutexGuard<'_, Page> {
		self.page.lock().unwrap_or_else(PoisonError::into_inner)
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
