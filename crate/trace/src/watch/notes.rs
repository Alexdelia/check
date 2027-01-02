use crate::part::Part;
use crate::trace_text::Trace;
use crate::watch::changed::Changed;
use crate::watch::ended::Ended;

#[derive(Debug)]
pub(crate) struct Notes {
	pub after_mark: Option<Trace>,
	pub call_count: u64,
	pub changed_list: Vec<Changed>,
	pub ended_list: Vec<Ended>,
	pub part_list: Vec<Part>,
}
