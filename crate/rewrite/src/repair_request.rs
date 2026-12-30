use std::collections::BTreeMap;
use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;

use clock::Clock;
use tree::ByteRule;

use crate::{FormatRequest, PolicyTask, Reader};

#[derive(Clone, Copy)]
pub struct RepairRequest<'request> {
	pub clock: &'request dyn Clock,
	pub format_list: &'request [FormatRequest<'request>],
	pub held_map: &'request BTreeMap<PathBuf, ByteRule>,
	pub policy_list: &'request [PolicyTask],
	pub reader: &'request Reader,
	pub thread_count: usize,
}

impl Debug for RepairRequest<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("RepairRequest")
			.field("format_list", &self.format_list)
			.field("held_map", &self.held_map)
			.field("policy_list", &self.policy_list)
			.field("thread_count", &self.thread_count)
			.finish_non_exhaustive()
	}
}
