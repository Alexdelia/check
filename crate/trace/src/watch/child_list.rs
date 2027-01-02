use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

const MOST_LOOKS: usize = 8;

pub(crate) fn child_list(thread_folder: &Path) -> io::Result<BTreeSet<u32>> {
	let mut known = child_list_now(thread_folder)?;
	for _ in 0..MOST_LOOKS {
		let now = child_list_now(thread_folder)?;
		let is_same = now == known;
		known.extend(now);
		if is_same {
			break;
		}
	}
	Ok(known)
}

fn child_list_now(thread_folder: &Path) -> io::Result<BTreeSet<u32>> {
	let thread_list = match fs::read_dir(thread_folder) {
		Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeSet::new()),
		found => found?,
	};
	let mut child_set = BTreeSet::new();
	for entry in thread_list {
		let thread = entry?.path();
		let text = match fs::read_to_string(thread.join("children")) {
			Err(_) if !thread.exists() => continue,
			found => found?,
		};
		child_set.extend(
			text.split_whitespace()
				.filter_map(|word| word.parse::<u32>().ok()),
		);
	}
	Ok(child_set)
}
