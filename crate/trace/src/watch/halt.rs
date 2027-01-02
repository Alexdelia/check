use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use crate::watch::living_set::LivingSet;

#[derive(Clone, Debug, Default)]
pub struct Halt(Arc<Moment>);

#[derive(Debug, Default)]
struct Moment {
	is_told: AtomicBool,
	living_set: OnceLock<LivingSet>,
}

impl Halt {
	pub(crate) fn found_at_work(&self, number: u32, start: u64) -> bool {
		self.0
			.living_set
			.get()
			.is_some_and(|known| known.holds(number, start))
	}

	pub(crate) fn is_told(&self) -> bool {
		self.0.is_told.load(Ordering::SeqCst)
	}

	pub fn tell(&self) {
		if !self.0.is_told.swap(true, Ordering::SeqCst) {
			let _: &LivingSet = self.0.living_set.get_or_init(LivingSet::now);
		}
	}
}
