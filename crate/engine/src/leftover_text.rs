use std::collections::BTreeSet;

use proc::Leftover;

const SHOWN: usize = 4;

pub(crate) fn leftover_text(leftover_list: &[Leftover]) -> Option<String> {
	let mut known_set = BTreeSet::new();
	let different_list: Vec<&Leftover> = leftover_list
		.iter()
		.filter(|leftover| known_set.insert(leftover.pid))
		.collect();
	if different_list.is_empty() {
		return None;
	}
	let mut part_list: Vec<String> = different_list
		.iter()
		.take(SHOWN)
		.map(|leftover| {
			format!(
				"{name} (pid {pid})",
				name = leftover.name.display(),
				pid = leftover.pid
			)
		})
		.collect();
	let hidden = different_list.len().saturating_sub(SHOWN);
	if hidden > 0 {
		part_list.push(format!("+{hidden} more"));
	}
	Some(format!(
		"left running: {names}, ended",
		names = part_list.join(", ")
	))
}
