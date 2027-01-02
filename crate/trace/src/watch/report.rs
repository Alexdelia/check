use std::io;

use launcher::Reason;

use crate::part::Part;
use crate::trace_text::Trace;
use crate::watch::changed::Changed;
use crate::watch::ended::Ended;

#[derive(Debug)]
pub struct Report {
	pub after_mark: Option<Trace>,
	pub at_work_list: Vec<(u32, usize)>,
	pub call_count: u64,
	pub changed_list: Vec<Changed>,
	pub ended_list: Vec<Ended>,
	pub not_started: Option<io::Error>,
	pub part_list: Vec<Part>,
	pub trace: Result<(), Reason>,
}

impl Report {
	#[must_use]
	pub const fn not_traced(reason: Reason, not_started: Option<io::Error>) -> Self {
		Self {
			after_mark: None,
			at_work_list: Vec::new(),
			call_count: 0,
			changed_list: Vec::new(),
			ended_list: Vec::new(),
			not_started,
			part_list: Vec::new(),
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
