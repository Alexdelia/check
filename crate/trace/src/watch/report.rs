use std::io;

use launcher::Reason;

use crate::trace_text::Trace;
use crate::watch::changed::Changed;

#[derive(Debug)]
pub struct Report {
	pub changed_list: Vec<Changed>,
	pub not_started: Option<io::Error>,
	pub trace: Result<Trace, Reason>,
}

impl Report {
	pub(crate) const fn not_traced(reason: Reason, not_started: Option<io::Error>) -> Self {
		Self {
			changed_list: Vec::new(),
			not_started,
			trace: Err(reason),
		}
	}

	pub(crate) fn without_privilege(self) -> Self {
		Self {
			changed_list: vec![Changed::AnyPrivilege],
			..self
		}
	}
}
