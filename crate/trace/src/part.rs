use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{Access, Trace, Unseen};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LookCount {
	pub listed: u32,
	pub looked: u32,
	pub opened: u32,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Part {
	pub argument_list: Vec<OsString>,
	pub directory: PathBuf,
	pub is_open: bool,
	pub look_map: BTreeMap<PathBuf, LookCount>,
	pub number: usize,
	pub parent: Option<(u32, usize)>,
	pub process: u32,
	pub shared: Arc<Share>,
	pub trace: Trace,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Share {
	pub look_map: BTreeMap<PathBuf, LookCount>,
	pub trace: Trace,
}

impl Part {
	#[must_use]
	pub fn access(&self, path: &Path) -> Option<Access> {
		self.trace_list()
			.into_iter()
			.filter_map(|trace| trace.access_map.get(path).copied())
			.reduce(Access::stronger)
	}

	pub fn cut_short(&mut self, reason: &str) {
		self.look_map.clear();
		self.trace
			.unseen_list
			.push(Unseen::NotFollowed(reason.to_owned()));
	}

	#[must_use]
	pub fn is_complete(&self) -> bool {
		self.trace_list().into_iter().all(is_followed)
	}

	#[must_use]
	pub fn look_count(&self, path: &Path) -> Option<LookCount> {
		[&self.look_map, &self.shared.look_map]
			.into_iter()
			.filter_map(|look_map| look_map.get(path).copied())
			.reduce(|mut count, other| {
				count.add(other);
				count
			})
	}

	pub(crate) const fn name(&self) -> (u32, usize) {
		(self.process, self.number)
	}

	#[must_use]
	pub fn trace_list(&self) -> [&Trace; 2] {
		[&self.trace, &self.shared.trace]
	}
}

pub(crate) fn is_followed(trace: &Trace) -> bool {
	!trace
		.unseen_list
		.iter()
		.any(|unseen| matches!(unseen, Unseen::AsyncRing | Unseen::NotFollowed(_)))
}
