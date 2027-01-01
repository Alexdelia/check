use crate::Severity;
use crate::guess::anchor::Anchor;
use crate::guess::file_search::Hit;
use crate::guess::line_message::trimmed;

pub(crate) struct PlacedHit<'run> {
	pub anchor: Anchor,
	pub hit: Hit<'run>,
}

impl PlacedHit<'_> {
	pub(crate) fn lead<'line>(&self, line: &'line str) -> &'line str {
		line.get(..self.hit.start).unwrap_or_default()
	}

	pub(crate) fn leads(&self, line: &str) -> bool {
		let lead = self.lead(line);
		let is_table = lead.contains('|') && line.trim_end().ends_with('|');
		let word = trimmed(lead);
		(is_table || !lead.contains('|'))
			&& (word.is_empty() || Severity::from_long_word(word).is_some())
	}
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
