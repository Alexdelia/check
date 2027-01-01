use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::{Trace, Unseen};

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
	pub look_map: BTreeMap<PathBuf, LookCount>,
	pub number: usize,
	pub parent: Option<(u32, usize)>,
	pub process: u32,
	pub trace: Trace,
}

impl Part {
	pub fn cut_short(&mut self, reason: &str) {
		self.look_map.clear();
		self.trace
			.unseen_list
			.push(Unseen::NotFollowed(reason.to_owned()));
	}

	#[must_use]
	pub fn is_complete(&self) -> bool {
		!self
			.trace
			.unseen_list
			.iter()
			.any(|unseen| matches!(unseen, Unseen::AsyncRing | Unseen::NotFollowed(_)))
	}
}
