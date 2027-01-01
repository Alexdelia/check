use std::fs;
use std::iter;

use serde::{Deserialize, Serialize};

use crate::difference::Difference;
use crate::record::WalkFolder;
use crate::step::Step;
use crate::step_text::difference_text;

pub(crate) const REPEAT_FOLDER: &str = "repeat";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Smallest {
	pub asked: usize,
	pub difference: Difference,
	#[serde(default)]
	pub is_cut: bool,
	pub is_seen: bool,
	pub step_list: Vec<Step>,
}

impl Smallest {
	pub(crate) fn read(folder: &WalkFolder, step: u64) -> Option<Self> {
		let path = folder.root.join(REPEAT_FOLDER).join(format!("{step}.json"));
		serde_json::from_slice(&fs::read(path).ok()?).ok()
	}

	pub(crate) fn text(&self) -> String {
		let head = difference_text(&self.difference);
		let cut = match (self.is_cut, self.is_seen) {
			(false, _) => "",
			(true, false) => ", the tries ran out, raise `--limit`",
			(true, true) => ", not the smallest set, the tries ran out, raise `--limit`",
		};
		if !self.is_seen {
			return format!(
				"not seen again in {asked} tries{cut}: {head}\n",
				asked = self.asked
			);
		}
		let line_list = self.step_list.iter().map(|step| {
			let disturbance = step
				.disturbance
				.text()
				.map_or_else(String::new, |text| format!(", {text}"));
			format!(
				"  {number} {kind}: {what} | {question}{disturbance}\n",
				kind = step.kind.text(),
				number = step.number,
				question = step.question.text(),
				what = step.what
			)
		});
		iter::once(format!(
			"seen again with {count} of the steps, {asked} tries{cut}: {head}\n",
			asked = self.asked,
			count = self.step_list.len()
		))
		.chain(line_list)
		.collect()
	}
}
