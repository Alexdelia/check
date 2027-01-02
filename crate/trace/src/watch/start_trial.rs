use std::sync::Arc;

use crate::watch::image_trail::Image;
use crate::watch::part_arena::PartId;
use crate::watch::program::Program;
use crate::watch::start_seed::StartSeed;

#[derive(Clone, Debug)]
pub(crate) struct StartTrial {
	pub before: Arc<Program>,
	pub next: Option<PartId>,
	pub program: Arc<Program>,
	pub seed: Option<StartSeed>,
	pub thread: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StartOutcome {
	Failed,
	Open,
	Started,
	Unsure,
}

impl StartTrial {
	pub(crate) fn outcome(
		&self,
		before: Option<Image>,
		now: Image,
		caller: Option<u32>,
		seed_now: impl FnOnce() -> Option<StartSeed>,
	) -> StartOutcome {
		if before.is_none_or(|image| image.layout != now.layout) {
			return StartOutcome::Started;
		}
		match (self.seed, seed_now()) {
			(Some(known), Some(found)) if known != found => StartOutcome::Started,
			_ if caller != Some(self.thread) => StartOutcome::Open,
			(Some(_), Some(_)) => StartOutcome::Failed,
			_ => StartOutcome::Unsure,
		}
	}
}
