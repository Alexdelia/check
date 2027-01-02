use std::collections::BTreeSet;
use std::fs;

const MOST_LOOKS: usize = 8;

pub(crate) fn child_list(process: u32) -> BTreeSet<u32> {
	let mut known = child_list_now(process);
	for _ in 0..MOST_LOOKS {
		let now = child_list_now(process);
		let is_same = now == known;
		known.extend(now);
		if is_same {
			break;
		}
	}
	known
}

fn child_list_now(process: u32) -> BTreeSet<u32> {
	let Ok(thread_list) = fs::read_dir(format!("/proc/{process}/task")) else {
		return BTreeSet::new();
	};
	thread_list
		.filter_map(|entry| fs::read_to_string(entry.ok()?.path().join("children")).ok())
		.flat_map(|text| {
			text.split_whitespace()
				.filter_map(|word| word.parse().ok())
				.collect::<Vec<u32>>()
		})
		.collect()
}
