use std::iter::once;
use std::mem::take;

use crate::glob_scan::GlobScan;

const ALTERNATIVE_LIMIT: usize = 256;

pub(crate) fn alternative_list(glob: &str) -> Result<Vec<String>, String> {
	let mut found = Vec::new();
	let mut pending = vec![glob.to_owned()];
	while let Some(text) = pending.pop() {
		match expanded(&text) {
			Some(option_list) => pending.extend(option_list.into_iter().rev()),
			None => found.push(text),
		}
		if pending.len().saturating_add(found.len()) > ALTERNATIVE_LIMIT {
			return Err(format!(
				"stands for more than {ALTERNATIVE_LIMIT} patterns, use fewer groups in braces"
			));
		}
	}
	Ok(found)
}

fn expanded(text: &str) -> Option<Vec<String>> {
	group_list(text)
		.into_iter()
		.find_map(|(open, separator_list, close)| {
			let inside = text.get(open.saturating_add(1)..close)?;
			let scan = GlobScan::of(inside);
			let is_path = scan.sign_list.iter().any(|&(_, letter)| letter == '/');
			if !is_path && !scan.holds_wildcard() {
				return None;
			}
			let before = text.get(..open)?;
			let after = text.get(close.saturating_add(1)..)?;
			let start_list = once(open).chain(separator_list.iter().copied());
			let end_list = separator_list.iter().copied().chain(once(close));
			start_list
				.zip(end_list)
				.map(|(start, end)| {
					let option = text.get(start.saturating_add(1)..end)?;
					Some(format!("{before}{option}{after}"))
				})
				.collect()
		})
}

fn group_list(text: &str) -> Vec<(usize, Vec<usize>, usize)> {
	let mut found = Vec::new();
	let mut depth = 0_usize;
	let mut open = 0;
	let mut separator_list = Vec::new();
	for (at, letter) in GlobScan::of(text).sign_list {
		match letter {
			'{' => {
				if depth == 0 {
					open = at;
				}
				depth = depth.saturating_add(1);
			}
			',' if depth == 1 => separator_list.push(at),
			'}' if depth == 1 => {
				depth = 0;
				found.push((open, take(&mut separator_list), at));
			}
			'}' => depth = depth.saturating_sub(1),
			_ => {}
		}
	}
	found
}
