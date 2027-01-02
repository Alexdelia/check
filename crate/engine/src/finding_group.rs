use std::collections::HashMap;
use std::path::Path;

use finding::Finding;

const PLACE_LIMIT: usize = 10;

type Text<'finding> = (
	&'finding Path,
	Option<&'finding str>,
	&'finding str,
	Option<&'finding str>,
);

#[derive(Debug)]
pub(crate) struct FindingGroup<'finding> {
	first: &'finding Finding,
	place_list: Vec<String>,
}

impl<'finding> FindingGroup<'finding> {
	pub(crate) fn also_text(&self) -> Option<String> {
		if self.place_list.is_empty() {
			return None;
		}
		let shown = self
			.place_list
			.iter()
			.take(PLACE_LIMIT)
			.map(String::as_str)
			.collect::<Vec<_>>()
			.join(" ");
		Some(match self.hidden() {
			0 => format!("also at {shown}"),
			hidden => format!("also at {shown} +{hidden}"),
		})
	}

	pub(crate) const fn count(&self) -> usize {
		self.place_list.len().saturating_add(1)
	}

	pub(crate) const fn first(&self) -> &'finding Finding {
		self.first
	}

	pub(crate) const fn hidden(&self) -> usize {
		self.place_list.len().saturating_sub(PLACE_LIMIT)
	}

	pub(crate) fn list(finding_list: Vec<&'finding Finding>) -> Vec<Self> {
		let mut position_map: HashMap<Text<'finding>, usize> = HashMap::new();
		let mut group_list: Vec<Self> = Vec::new();
		for finding in finding_list {
			let found = text_and_place(finding);
			if let Some((text, place)) = found {
				let next = group_list.len();
				let position = *position_map.entry(text).or_insert(next);
				if let Some(known) = group_list.get_mut(position) {
					known.place_list.push(place);
					continue;
				}
			}
			group_list.push(Self {
				first: finding,
				place_list: Vec::new(),
			});
		}
		group_list
	}
}

fn text_and_place(finding: &Finding) -> Option<(Text<'_>, String)> {
	let line = finding.line?;
	let place = finding
		.column
		.map_or_else(|| line.to_string(), |column| format!("{line}:{column}"));
	let text = (
		finding.path.as_deref()?,
		finding.code.as_deref(),
		finding.message.as_str(),
		finding.detail.as_deref(),
	);
	Some((text, place))
}
