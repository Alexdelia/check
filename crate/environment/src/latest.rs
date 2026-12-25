use std::sync::{Arc, Mutex, PoisonError};

pub(crate) struct Latest<Known> {
	known: Mutex<Option<Arc<Known>>>,
}

impl<Known> Latest<Known> {
	pub(crate) const fn new() -> Self {
		Self {
			known: Mutex::new(None),
		}
	}

	pub(crate) fn or_new(
		&self,
		is_wanted: impl FnOnce(&Known) -> bool,
		work: impl FnOnce() -> Known,
	) -> Arc<Known> {
		let mut latest = self.known.lock().unwrap_or_else(PoisonError::into_inner);
		if let Some(known) = latest.as_ref().filter(|known| is_wanted(known)) {
			return Arc::clone(known);
		}
		let made = Arc::new(work());
		*latest = Some(Arc::clone(&made));
		made
	}
}
