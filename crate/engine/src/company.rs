use std::cell::Cell;

use capture::LocalFuture;
use tokio::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

#[derive(Debug, Default)]
pub(crate) struct Company {
	arrival_count: Cell<u64>,
	lock: RwLock<()>,
	writer_count: Cell<u64>,
}

#[derive(Debug)]
pub(crate) struct Visit<'run> {
	_stay: Stay<'run>,
	arrival_count: u64,
	company: &'run Company,
	had_company: bool,
	is_writer: bool,
}

#[derive(Debug)]
enum Stay<'run> {
	Alone { _guard: RwLockWriteGuard<'run, ()> },
	Beside { _guard: RwLockReadGuard<'run, ()> },
}

impl Company {
	pub(crate) fn visit(&self, is_alone: bool, is_writer: bool) -> LocalFuture<'_, Visit<'_>> {
		Box::pin(async move {
			let stay = if is_alone {
				Stay::Alone {
					_guard: self.lock.write().await,
				}
			} else {
				Stay::Beside {
					_guard: self.lock.read().await,
				}
			};
			let had_company = self.writer_count.get() > 0;
			if is_writer {
				self.writer_count
					.set(self.writer_count.get().saturating_add(1));
				self.arrival_count
					.set(self.arrival_count.get().saturating_add(1));
			}
			Visit {
				_stay: stay,
				arrival_count: self.arrival_count.get(),
				company: self,
				had_company,
				is_writer,
			}
		})
	}
}

impl Visit<'_> {
	pub(crate) const fn was_alone(&self) -> bool {
		!self.had_company && self.company.arrival_count.get() == self.arrival_count
	}
}

impl Drop for Visit<'_> {
	fn drop(&mut self) {
		if self.is_writer {
			self.company
				.writer_count
				.set(self.company.writer_count.get().saturating_sub(1));
		}
	}
}
