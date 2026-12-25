use verdict::{RunRecord, Subject};

use crate::path_text::path_text;
use crate::{PlannedUnit, Reason};

const DEFINITION: &str = "definition";
const RANKED_PREFIX_LIST: [&str; 2] = ["program ", "config "];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Why<'run> {
	pub is_expired: bool,
	pub is_forced: bool,
	pub is_outdated: bool,
	pub last: Option<&'run RunRecord>,
	pub record: &'run RunRecord,
	pub run_list: &'run [PlannedUnit],
}

impl Why<'_> {
	fn changed_file(&self, first: &PlannedUnit, last: &RunRecord) -> Reason {
		if let Subject::File(path) = &first.subject {
			return Reason::File {
				more: self.run_list.len().saturating_sub(1),
				path: path_text(path),
			};
		}
		let input_list = self.record.changed_input(last);
		match input_list.first() {
			Some(path) => Reason::File {
				more: input_list.len().saturating_sub(1),
				path: path.clone(),
			},
			None if last.passed => Reason::NotStored,
			None => Reason::FailedBefore,
		}
	}

	pub(crate) fn reason(&self) -> Option<Reason> {
		let first = self.run_list.first()?;
		let Some(last) = self.last else {
			return Some(Reason::New);
		};
		if self.is_forced {
			return Some(Reason::Forced);
		}
		if self.is_expired {
			return Some(Reason::Expired);
		}
		if self.is_outdated {
			return Some(Reason::Recorded);
		}
		let mut part_list = self.record.changed_part(last);
		part_list.sort_by_key(|name| rank(name));
		if let Some(name) = part_list.first() {
			return Some(Reason::Part {
				more: part_list.len().saturating_sub(1),
				name: name.clone(),
			});
		}
		Some(self.changed_file(first, last))
	}
}

fn rank(name: &str) -> usize {
	if name == DEFINITION {
		return 0;
	}
	RANKED_PREFIX_LIST
		.iter()
		.position(|prefix| name.starts_with(prefix))
		.unwrap_or(RANKED_PREFIX_LIST.len())
		.saturating_add(1)
}
