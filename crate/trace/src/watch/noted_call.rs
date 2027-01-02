use std::sync::Arc;

use listener::Notification;

use crate::part_log::CountWay;
use crate::watch::finding::Finding;
use crate::watch::process_state::Underway;
use crate::watch::program::Program;
use crate::watch::start_seed::StartSeed;

#[derive(Debug)]
pub(crate) struct NotedCall {
	pub finding_list: Vec<Finding>,
	pub line: u64,
	pub one: Underway,
	pub process: Option<u32>,
	pub start: Option<Start>,
	pub way: CountWay,
}

#[derive(Clone, Debug)]
pub(crate) struct Start {
	pub is_apart: bool,
	pub program: Arc<Program>,
	pub seed: Option<StartSeed>,
}

impl NotedCall {
	pub(crate) fn needs_known_children(&self) -> bool {
		self.start.as_ref().is_some_and(|start| start.is_apart)
			|| self
				.finding_list
				.iter()
				.any(|finding| matches!(finding, Finding::Adopter | Finding::Document(_)))
	}

	pub(crate) const fn new(
		found: &Notification,
		line: u64,
		way: CountWay,
		finding_list: Vec<Finding>,
	) -> Self {
		Self {
			finding_list,
			line,
			one: Underway::of(found),
			process: None,
			start: None,
			way,
		}
	}
}
