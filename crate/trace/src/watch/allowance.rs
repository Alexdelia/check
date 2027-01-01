use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug)]
pub(crate) struct Allowance(Arc<AtomicUsize>);

#[derive(Debug)]
pub(crate) struct Allowed<Held> {
	allowance: Allowance,
	count: usize,
	held: Held,
}

impl Allowance {
	pub(crate) fn hold<Held>(&self, count: usize, held: Held) -> Option<Allowed<Held>> {
		self.take(count).then(|| Allowed {
			allowance: self.clone(),
			count,
			held,
		})
	}

	pub(crate) fn new(count: usize) -> Self {
		Self(Arc::new(AtomicUsize::new(count)))
	}

	fn take(&self, count: usize) -> bool {
		self.0
			.try_update(Ordering::AcqRel, Ordering::Acquire, |free| {
				free.checked_sub(count)
			})
			.is_ok()
	}
}

impl<Held> Allowed<Held> {
	pub(crate) const fn held(&self) -> &Held {
		&self.held
	}
}

impl<Held> Drop for Allowed<Held> {
	fn drop(&mut self) {
		let _before = self.allowance.0.fetch_add(self.count, Ordering::AcqRel);
	}
}
