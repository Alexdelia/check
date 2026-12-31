use crate::guess::anchor::Anchor;
use crate::guess::file_search::Hit;

pub(crate) struct PlacedHit<'run> {
	pub anchor: Anchor,
	pub hit: Hit<'run>,
}

pub(crate) fn placed<'run>(line: &str, hit_list: &[Hit<'run>]) -> Option<PlacedHit<'run>> {
	let place = |hit: &Hit<'run>, read: fn(&str) -> Option<Anchor>| {
		let anchor = read(line.get(hit.end..)?)?;
		Some(PlacedHit {
			anchor: Anchor {
				end: hit.end.saturating_add(anchor.end),
				start: hit.end.saturating_add(anchor.start),
				..anchor
			},
			hit: *hit,
		})
	};
	hit_list
		.iter()
		.find_map(|hit| place(hit, Anchor::behind))
		.or_else(|| {
			hit_list
				.iter()
				.rev()
				.filter(|hit| hit.is_path_like())
				.find_map(|hit| place(hit, Anchor::line_word))
		})
}
