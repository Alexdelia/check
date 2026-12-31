use proc::Leftover;

const SHOWN: usize = 4;

pub(crate) fn leftover_text(leftover_list: &[Leftover]) -> Option<String> {
	if leftover_list.is_empty() {
		return None;
	}
	let mut part_list: Vec<String> = leftover_list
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
	let hidden = leftover_list.len().saturating_sub(SHOWN);
	if hidden > 0 {
		part_list.push(format!("+{hidden} more"));
	}
	Some(format!(
		"left running: {names}, ended",
		names = part_list.join(", ")
	))
}
