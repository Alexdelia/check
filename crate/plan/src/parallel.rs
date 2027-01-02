use std::num::NonZeroUsize;
use std::thread;

use capture::parallel_map;

pub(crate) fn core_count() -> usize {
	thread::available_parallelism().map_or(1, NonZeroUsize::get)
}

pub(crate) fn map<Item, Output, Work>(item_list: &[Item], work: Work) -> Vec<Output>
where
	Item: Sync,
	Output: Send,
	Work: Fn(&Item) -> Output + Sync,
{
	parallel_map(core_count(), item_list, work)
}
