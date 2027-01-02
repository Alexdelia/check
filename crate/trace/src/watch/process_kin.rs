use std::collections::BTreeSet;
use std::sync::Arc;

use launcher::ProcessRow;

use crate::watch::image_trail::Image;
use crate::watch::part_arena::PartId;
use crate::watch::program::Program;
use crate::watch::start_trial::StartTrial;

#[derive(Clone, Debug)]
pub(crate) struct ProcessKin {
	pub adopts_orphans: Option<bool>,
	pub gives_descriptors: bool,
	pub image: Option<Image>,
	pub listing_set: BTreeSet<i32>,
	pub parent: u32,
	pub part: PartId,
	pub program: Arc<Program>,
	pub shares_descriptors: bool,
	pub start: u64,
	pub start_trial: Option<StartTrial>,
}

impl ProcessKin {
	pub(crate) fn new(row: Option<&ProcessRow>, part: PartId, program: Arc<Program>) -> Self {
		Self {
			adopts_orphans: None,
			gives_descriptors: false,
			image: row.map(Image::of),
			listing_set: BTreeSet::new(),
			parent: row.map_or(0, |known| known.parent),
			part,
			program,
			shares_descriptors: false,
			start: row.map_or(0, |known| known.start),
			start_trial: None,
		}
	}
}
