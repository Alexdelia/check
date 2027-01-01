const HALF_LENGTH: usize = 1 << 20;

#[derive(Clone, Debug)]
pub(crate) struct Excerpt<'text> {
	pub is_cut: bool,
	pub part_list: Vec<&'text str>,
}

impl<'text> Excerpt<'text> {
	pub(crate) fn of(gap_list: Vec<&'text str>) -> Self {
		let length: usize = gap_list.iter().map(|gap| gap.len()).sum();
		if length <= HALF_LENGTH.saturating_mul(2) {
			return Self {
				is_cut: false,
				part_list: gap_list,
			};
		}
		let mut part_list = taken(gap_list.iter().copied(), head);
		let mut tail_list = taken(gap_list.iter().rev().copied(), tail);
		tail_list.reverse();
		part_list.append(&mut tail_list);
		Self {
			is_cut: true,
			part_list,
		}
	}
}

fn head(text: &str, length: usize) -> &str {
	text.get(..text.floor_char_boundary(length))
		.map_or("", |part| {
			part.rsplit_once('\n').map_or(part, |(whole, _)| whole)
		})
}

fn tail(text: &str, length: usize) -> &str {
	let start = text.len().saturating_sub(length);
	text.get(text.ceil_char_boundary(start)..)
		.map_or("", |part| {
			part.split_once('\n').map_or(part, |(_, whole)| whole)
		})
}

fn taken<'text>(
	gap_iter: impl Iterator<Item = &'text str>,
	cut: fn(&str, usize) -> &str,
) -> Vec<&'text str> {
	let mut room = HALF_LENGTH;
	let mut part_list = Vec::new();
	for gap in gap_iter {
		if gap.len() > room {
			part_list.push(cut(gap, room));
			break;
		}
		room = room.saturating_sub(gap.len());
		part_list.push(gap);
	}
	part_list
}
