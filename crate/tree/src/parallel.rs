use std::num::NonZeroUsize;
use std::thread;

use capture::parallel_map;

const ITEM_COUNT_PER_WORKER: usize = 16;

pub(crate) fn map<Item, Output, Work>(item_list: &[Item], work: Work) -> Vec<Output>
where
	Item: Sync,
	Output: Send,
	Work: Fn(&Item) -> Output + Sync,
{
	parallel_map(worker_count(item_list.len()), item_list, work)
}

fn worker_count(item_count: usize) -> usize {
	let core_count = thread::available_parallelism().map_or(1, NonZeroUsize::get);
	item_count.div_ceil(ITEM_COUNT_PER_WORKER).min(core_count)
}
