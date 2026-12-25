use std::num::NonZeroUsize;
use std::thread;

pub(crate) fn worker_count() -> usize {
	thread::available_parallelism().map_or(1, NonZeroUsize::get)
}
