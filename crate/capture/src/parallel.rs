use std::panic::resume_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, Builder, ScopedJoinHandle};

pub fn both<Left, Right, LeftWork, RightWork>(left: LeftWork, right: RightWork) -> (Left, Right)
where
	Left: Send,
	LeftWork: Fn() -> Left + Sync,
	RightWork: FnOnce() -> Right,
{
	thread::scope(|scope| {
		let worker = Builder::new().spawn_scoped(scope, &left);
		let right_output = right();
		let left_output = worker.map_or_else(|_| left(), joined);
		(left_output, right_output)
	})
}

pub fn parallel_map<'item, Item, Output, Work>(
	thread_count: usize,
	item_list: &'item [Item],
	work: Work,
) -> Vec<Output>
where
	Item: Sync,
	Output: Send,
	Work: Fn(&'item Item) -> Output + Sync,
{
	let helper_count = thread_count.min(item_list.len()).saturating_sub(1);
	if helper_count == 0 {
		return item_list.iter().map(work).collect();
	}
	let next = AtomicUsize::new(0);
	let part = || worked(item_list, &next, &work);
	let mut output_list = thread::scope(|scope| {
		let mut helper_list = Vec::new();
		for _ in 0..helper_count {
			helper_list.extend(Builder::new().spawn_scoped(scope, part));
		}
		let mut own_list = part();
		own_list.extend(helper_list.into_iter().flat_map(joined));
		own_list
	});
	output_list.sort_unstable_by_key(|output| output.0);
	output_list.into_iter().map(|(_, output)| output).collect()
}

fn joined<Output>(worker: ScopedJoinHandle<'_, Output>) -> Output {
	worker
		.join()
		.unwrap_or_else(|payload| resume_unwind(payload))
}

fn worked<'item, Item, Output>(
	item_list: &'item [Item],
	next: &AtomicUsize,
	work: &dyn Fn(&'item Item) -> Output,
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
