use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use launcher::ProcessRow;

use crate::watch::part_arena::PartId;
use crate::watch::program::Program;

const MOST_PARTS: usize = 64;
const UNREADABLE: [u64; 3] = [0; 3];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Image {
	pub layout: [u64; 3],
	pub session: u32,
}

#[derive(Debug, Default)]
pub(crate) struct ImageTrail(BTreeMap<Image, Trail>);

#[derive(Clone, Debug, Default)]
pub(crate) struct Trail {
	pub part_set: BTreeSet<PartId>,
	pub program: Arc<Program>,
}

impl Image {
	pub(crate) fn is_readable(self) -> bool {
		self.layout != UNREADABLE
	}

	pub(crate) const fn of(row: &ProcessRow) -> Self {
		Self {
			layout: row.image,
			session: row.session,
		}
	}
}

impl ImageTrail {
	pub(crate) fn add(&mut self, image: Image, part: PartId, program: &Arc<Program>) {
		let trail = self.0.entry(image).or_insert_with(|| Trail {
			part_set: BTreeSet::new(),
			program: Arc::clone(program),
		});
		if trail.part_set.len() <= MOST_PARTS {
			let _: bool = trail.part_set.insert(part);
		}
	}

	pub(crate) fn of(&self, image: Image) -> Option<&Trail> {
		self.0
			.get(&image)
			.filter(|trail| image.is_readable() && trail.part_set.len() <= MOST_PARTS)
	}
}
