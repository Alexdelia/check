use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Debug, Default)]
pub(crate) struct SessionSet(Arc<Mutex<BTreeSet<u32>>>);

impl SessionSet {
	pub(crate) fn add(&self, session: u32) {
		let _: bool = self.known().insert(session);
	}

	pub(crate) fn contains(&self, session: u32) -> bool {
		self.known().contains(&session)
	}

	fn known(&self) -> MutexGuard<'_, BTreeSet<u32>> {
		self.0.lock().unwrap_or_else(PoisonError::into_inner)
	}

	pub(crate) fn list(&self) -> Vec<u32> {
		self.known().iter().copied().collect()
	}
}
