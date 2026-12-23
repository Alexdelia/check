use std::iter;
use std::num::NonZeroUsize;
use std::panic::resume_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

const ITEM_COUNT_PER_WORKER: usize = 16;

pub(crate) fn map<Item, Output, Work>(item_list: &[Item], work: Work) -> Vec<Output>
where
	Item: Sync,
	Output: Send,
	Work: Fn(&Item) -> Output + Sync,
{
	let worker_count = worker_count(item_list.len());
	if worker_count <= 1 {
		return item_list.iter().map(work).collect();
	}
	let next = AtomicUsize::new(0);
	let mut output_list = thread::scope(|scope| {
		let worker_list: Vec<_> =
			iter::repeat_with(|| scope.spawn(|| worked(item_list, &next, &work)))
				.take(worker_count)
				.collect();
		worker_list
			.into_iter()
			.flat_map(|worker| {
				worker
					.join()
					.unwrap_or_else(|payload| resume_unwind(payload))
			})
			.collect::<Vec<_>>()
	});
	output_list.sort_unstable_by_key(|output| output.0);
	output_list.into_iter().map(|(_, output)| output).collect()
}

fn worked<Item, Output>(
	item_list: &[Item],
	next: &AtomicUsize,
	work: &dyn Fn(&Item) -> Output,
) -> Vec<(usize, Output)> {
	let mut output_list = Vec::new();
	loop {
		let position = next.fetch_add(1, Ordering::Relaxed);
		let Some(item) = item_list.get(position) else {
			return output_list;
		};
		output_list.push((position, work(item)));
	}
}

fn worker_count(item_count: usize) -> usize {
	let core_count = thread::available_parallelism().map_or(1, NonZeroUsize::get);
	item_count.div_ceil(ITEM_COUNT_PER_WORKER).min(core_count)
}
