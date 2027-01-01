use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::byte_path::joined;
use crate::path_use::Moment;
use crate::watch::finding::Finding;
use crate::watch::seen_look::{LookAnswer, SeenLook};
use crate::watch::thing::is_missing;

const MOST: usize = 50_000;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Look {
	pub folder: Option<Vec<u8>>,
	pub path: Vec<u8>,
	pub way: LookWay,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum LookWay {
	Follows,
	OfLink,
	Opens(u64),
}

#[derive(Debug, Default)]
pub(crate) struct KnownLookSet {
	keeps_findings: bool,
	known: Mutex<HashMap<Look, SeenLook>>,
}

impl KnownLookSet {
	pub(crate) fn add(&self, look: Look, finding_list: &[Finding]) {
		let Some(answer) = look.answer_for_everybody(finding_list) else {
			return;
		};
		let mut known = self.known();
		if known.len() >= MOST {
			known.clear();
		}
		drop(known.insert(
			look,
			SeenLook {
				answer,
				finding_list: self.keeps_findings.then(|| finding_list.into()),
			},
		));
	}

	pub(crate) fn find(&self, look: &Look) -> Option<SeenLook> {
		let seen = self.known().get(look).cloned()?;
		(seen.answer == LookAnswer::There || look.finds_nothing()).then_some(seen)
	}

	pub(crate) fn forget(&self) {
		self.known().clear();
	}

	fn known(&self) -> MutexGuard<'_, HashMap<Look, SeenLook>> {
		self.known.lock().unwrap_or_else(PoisonError::into_inner)
	}

	pub(crate) fn new(keeps_findings: bool) -> Self {
		Self {
			keeps_findings,
			known: Mutex::default(),
		}
	}
}

impl Look {
	fn answer_for_everybody(&self, finding_list: &[Finding]) -> Option<LookAnswer> {
		let is_opened = matches!(self.way, LookWay::Opens(_));
		let has_plain_findings = finding_list.iter().all(|finding| {
			is_seen(finding)
				|| matches!(
					finding,
					Finding::Counted(_)
						| Finding::Done(_)
						| Finding::Folder(_)
						| Finding::Named(..)
				)
		});
		if !has_plain_findings {
			return None;
		}
		let has = |moment| finding_list.iter().any(|one| one.has_moment(moment));
		if has(Moment::Absent) {
			return Some(LookAnswer::Absent);
		}
		let is_there = if is_opened {
			has(Moment::Read)
		} else {
			finding_list.iter().any(is_seen)
		};
		is_there.then_some(LookAnswer::There)
	}

	fn finds_nothing(&self) -> bool {
		let whole = joined(self.folder.as_deref().unwrap_or_default(), &self.path);
		is_missing(whole, self.way != LookWay::OfLink)
	}
}

const fn is_seen(finding: &Finding) -> bool {
	matches!(finding, Finding::Seen(..))
}
