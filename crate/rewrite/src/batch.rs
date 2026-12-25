use std::mem;
use std::num::NonZeroUsize;

const BYTE_LIMIT: usize = 100 * 1024;
const SMALLEST_SHARE: usize = 4;

pub(crate) fn batch_list<T, S>(item_list: Vec<T>, limit: usize, size: S) -> Vec<Vec<T>>
where
	S: Fn(&T) -> usize,
{
	let mut finished = Vec::new();
	let mut open = Vec::new();
	let mut open_size = 0_usize;
	for item in item_list {
		let item_size = size(&item);
		let is_full =
			open.len() >= limit.max(1) || open_size.saturating_add(item_size) > BYTE_LIMIT;
		if is_full && !open.is_empty() {
			finished.push(mem::take(&mut open));
			open_size = 0;
		}
		open_size = open_size.saturating_add(item_size);
		open.push(item);
	}
	if !open.is_empty() {
		finished.push(open);
	}
	finished
}

pub(crate) fn halves<T>(mut batch: Vec<T>) -> (Vec<T>, Vec<T>) {
	let second = batch.split_off(batch.len().div_ceil(2));
	(batch, second)
}

pub(crate) fn share(file_count: usize, permit_count: usize) -> usize {
	let worker_count = NonZeroUsize::new(permit_count).unwrap_or(NonZeroUsize::MIN);
	file_count.div_ceil(worker_count.get()).max(SMALLEST_SHARE)
}
