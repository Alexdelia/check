use verdict::{RunRecord, Subject};

use crate::path_text::path_text;
use crate::{OnlySeen, PlannedUnit, Reason};

const DEFINITION: &str = "definition";
pub(crate) const GIT_STATE: Reason = Reason::Repository {
	cause: None,
	more: 0,
};
const ROOT: &str = ".";
const SEPARATOR: char = '/';
const RANKED_PREFIX_LIST: [&str; 2] = ["program ", "config "];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Why<'run> {
	pub input: Option<&'run Reason>,
	pub is_expired: bool,
	pub is_forced: bool,
	pub last: Option<&'run RunRecord>,
	pub record: &'run RunRecord,
	pub run_list: &'run [PlannedUnit],
	pub unstored: Option<&'run str>,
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
		if self.is_forced && self.last.is_some() {
			return Some(Reason::Forced);
		}
		if let Some(cause) = self.unstored {
			return Some(Reason::Unstored(cause.to_owned()));
		}
		let Some(last) = self.last else {
			return Some(Reason::New);
		};
		if self.is_expired {
			return Some(Reason::Expired);
		}
		if let Some(input) = self.input {
			return Some(self.told_input(input, last));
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

	fn told_input(&self, input: &Reason, last: &RunRecord) -> Reason {
		if *input == GIT_STATE {
			let changed_list = self.record.changed_input(last);
			return Reason::Repository {
				more: changed_list.len().saturating_sub(1),
				cause: changed_list.into_iter().next(),
			};
		}
		if let Reason::OnlySeen(seen) = input {
			return Reason::OnlySeen(OnlySeen {
				cause: Box::new(self.told_input(&seen.cause, last)),
				..seen.clone()
			});
		}
		let Reason::Input { label, more } = input else {
			return input.clone();
		};
		let in_the_folder = |name_list: Vec<String>| {
			name_list
				.into_iter()
				.find(|path| is_directly_in(path, label))
		};
		let new = in_the_folder(self.record.new_input(last));
		let gone = in_the_folder(last.new_input(self.record));
		match (new, gone) {
			(Some(path), _) => Reason::NewFile { more: *more, path },
			(None, Some(path)) => Reason::Gone { more: *more, path },
			(None, None) => input.clone(),
		}
	}
}

fn is_directly_in(path: &str, folder: &str) -> bool {
	let parent = path.rsplit_once(SEPARATOR).map_or(ROOT, |(above, _)| above);
	parent == folder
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
