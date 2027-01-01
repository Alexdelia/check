use std::path::Path;
use std::rc::Rc;

use crate::{Finding, Severity};

const PLACE_LIMIT: usize = 8;

#[derive(Clone, Debug)]
pub(crate) struct Draft {
	pub finding: Finding,
	pub is_open: bool,
	pub is_secondary: bool,
	pub place_list: Vec<Place>,
	pub weight: DraftWeight,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DraftWeight {
	Bare,
	Loose,
	State,
	Whole,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Inner {
	pub has_error: bool,
	pub is_empty: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Place {
	pub is_named: bool,
	pub text: Rc<str>,
}

impl Draft {
	pub(crate) fn is_bare(&self) -> bool {
		self.weight == DraftWeight::Bare
	}

	pub(crate) const fn is_waiting(&self) -> bool {
		self.is_open && matches!(self.weight, DraftWeight::Loose | DraftWeight::State)
	}

	pub(crate) const fn item(finding: Finding) -> Self {
		Self {
			finding,
			is_open: false,
			is_secondary: false,
			place_list: Vec::new(),
			weight: DraftWeight::Loose,
		}
	}
}

impl Inner {
	pub(crate) fn of(draft_list: &[Draft]) -> Self {
		let mut told_iter = draft_list.iter().filter(|draft| !draft.is_waiting());
		Self {
			has_error: told_iter
				.clone()
				.any(|draft| draft.finding.severity == Severity::Error),
			is_empty: told_iter.next().is_none(),
		}
	}
}

impl Place {
	pub(crate) fn is_certain(&self) -> bool {
		self.is_named || self.text.contains('/')
	}

	pub(crate) fn is_path_like(&self) -> bool {
		is_path_like(&self.text)
	}

	pub(crate) fn named(text: String) -> Self {
		Self {
			is_named: true,
			text: Rc::from(text),
		}
	}

	pub(crate) fn other(text: String) -> Self {
		Self {
			is_named: false,
			text: Rc::from(text),
		}
	}

	pub(crate) fn target(text: String) -> Self {
		let is_named = !text.contains(char::is_whitespace)
			&& (is_path_like(&text) || text.starts_with(char::is_uppercase));
		Self {
			is_named,
			text: Rc::from(text),
		}
	}
}

pub(crate) fn add_place_list(draft_list: &mut [Draft], place_list: &[Place]) {
	if place_list.is_empty() {
		return;
	}
	for draft in draft_list {
		let room = PLACE_LIMIT.saturating_sub(draft.place_list.len());
		draft
			.place_list
			.extend(place_list.iter().take(room).cloned());
	}
}

pub(crate) fn adopt(draft_list: &mut Vec<Draft>, remark: &Finding) -> bool {
	if !draft_list.iter().any(Draft::is_bare) {
		return false;
	}
	let has_primary = draft_list
		.iter()
		.any(|draft| draft.is_bare() && !draft.is_secondary);
	draft_list.retain(|draft| !(draft.is_bare() && draft.is_secondary && has_primary));
	for draft in draft_list.iter_mut().filter(|draft| draft.is_bare()) {
		draft.weight = DraftWeight::Whole;
		draft.finding = Finding {
			column: draft.finding.column,
			line: draft.finding.line,
			..remark.clone()
		};
	}
	true
}

fn is_path_like(text: &str) -> bool {
	let has_extension = Path::new(text)
		.extension()
		.is_some_and(|extension| !extension.is_empty());
	!text.contains("://") && (text.contains('/') || has_extension)
}
