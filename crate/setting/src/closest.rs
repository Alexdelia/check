const SUGGESTION_LIMIT: usize = 3;
const PREFIX_LENGTH: usize = 3;

#[must_use]
pub fn closest<'name>(wanted: &str, name_list: &[&'name str]) -> Vec<&'name str> {
	let tolerance = wanted.chars().count().div_ceil(3);
	let mut ranked: Vec<(usize, &str)> = name_list
		.iter()
		.filter_map(|&name| rank(wanted, name, tolerance).map(|rank| (rank, name)))
		.collect();
	ranked.sort_unstable();
	ranked
		.into_iter()
		.take(SUGGESTION_LIMIT)
		.map(|(_, name)| name)
		.collect()
}

pub(crate) fn distance(left: &str, right: &str) -> usize {
	let first: Vec<usize> = (0..=right.chars().count()).collect();
	left.chars()
		.zip(1..)
		.fold(first, |above, (letter, start)| {
			next_row(&above, start, letter, right)
		})
		.last()
		.copied()
		.unwrap_or_default()
}

pub(crate) fn quoted_list(name_list: &[&str]) -> String {
	name_list
		.iter()
		.map(|name| format!("'{name}'"))
		.collect::<Vec<_>>()
		.join(", ")
}

pub(crate) fn suggestion(wanted: &str, name_list: &[&str]) -> Option<String> {
	let found = closest(wanted, name_list);
	(!found.is_empty()).then(|| format!("did you mean {found}?", found = found_text(&found)))
}

fn found_text(found: &[&str]) -> String {
	found
		.iter()
		.map(|name| format!("'{name}'"))
		.collect::<Vec<_>>()
		.join(" or ")
}

fn next_row(above: &[usize], start: usize, letter: char, right: &str) -> Vec<usize> {
	let mut before = start;
	let mut row = vec![start];
	for (other, (diagonal, up)) in right.chars().zip(above.iter().zip(above.iter().skip(1))) {
		before = diagonal
			.saturating_add(usize::from(letter != other))
			.min(up.saturating_add(1))
			.min(before.saturating_add(1));
		row.push(before);
	}
	row
}

fn rank(wanted: &str, name: &str, tolerance: usize) -> Option<usize> {
	let far = distance(wanted, name);
	let shared = wanted.len() >= PREFIX_LENGTH && name.starts_with(wanted);
	(far <= tolerance || shared).then_some(far)
}
