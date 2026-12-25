use std::fmt::{self, Debug, Formatter};

use clock::Clock;

use crate::{FormatRequest, PolicyTask, Reader};

#[derive(Clone, Copy)]
pub struct RepairRequest<'request> {
	pub clock: &'request dyn Clock,
	pub format_list: &'request [FormatRequest<'request>],
	pub policy_list: &'request [PolicyTask],
	pub reader: &'request Reader,
	pub thread_count: usize,
}

impl Debug for RepairRequest<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("RepairRequest")
			.field("format_list", &self.format_list)
			.field("policy_list", &self.policy_list)
			.field("thread_count", &self.thread_count)
			.finish_non_exhaustive()
	}
}
