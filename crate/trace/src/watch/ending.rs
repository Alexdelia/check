use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, Default)]
pub struct Ending(Arc<AtomicBool>);

impl Ending {
	pub fn begin(&self) {
		self.0.store(true, Ordering::Release);
	}

	pub(crate) fn has_begun(&self) -> bool {
		self.0.load(Ordering::Acquire)
	}
}
