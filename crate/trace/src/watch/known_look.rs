use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::byte_path::joined;
use crate::path_use::Moment;
use crate::watch::finding::Finding;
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Answer {
	Absent,
	There,
}

#[derive(Debug, Default)]
pub(crate) struct KnownLookSet(Mutex<HashMap<Look, Answer>>);

impl KnownLookSet {
	pub(crate) fn add(&self, look: Look, finding_list: &[Finding]) {
		let Some(answer) = look.answer_for_everybody(finding_list) else {
			return;
		};
		let mut known = self.known();
		if known.len() >= MOST {
			known.clear();
		}
		let _: Option<Answer> = known.insert(look, answer);
	}

	pub(crate) fn contains(&self, look: &Look) -> bool {
		let answer = self.known().get(look).copied();
		match answer {
			Some(Answer::Absent) => look.finds_nothing(),
			Some(Answer::There) => true,
			None => false,
		}
	}

	pub(crate) fn forget(&self) {
		self.known().clear();
	}

	fn known(&self) -> MutexGuard<'_, HashMap<Look, Answer>> {
		self.0.lock().unwrap_or_else(PoisonError::into_inner)
	}
}

impl Look {
	fn answer_for_everybody(&self, finding_list: &[Finding]) -> Option<Answer> {
		let is_opened = matches!(self.way, LookWay::Opens(_));
		let has_plain_findings = finding_list.iter().all(|finding| {
			is_seen(finding)
				|| matches!(
					finding,
					Finding::Done(_) | Finding::Folder(_) | Finding::Named(..)
				)
		});
		if !has_plain_findings {
			return None;
		}
		let has = |moment| finding_list.iter().any(|one| one.has_moment(moment));
		if has(Moment::Absent) {
			return Some(Answer::Absent);
		}
		let is_there = if is_opened {
			has(Moment::Read)
		} else {
			finding_list.iter().any(is_seen)
		};
		is_there.then_some(Answer::There)
	}

	fn finds_nothing(&self) -> bool {
		let whole = joined(self.folder.as_deref().unwrap_or_default(), &self.path);
		is_missing(whole, self.way != LookWay::OfLink)
	}
}

const fn is_seen(finding: &Finding) -> bool {
	matches!(finding, Finding::Seen(..))
}
