use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::path_use::Moment;
use crate::watch::finding::Finding;

const MOST: usize = 50_000;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Look {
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
pub(crate) struct KnownLookSet(Mutex<HashSet<Look>>);

impl KnownLookSet {
	pub(crate) fn add(&self, look: Look, finding_list: &[Finding]) {
		if !look.says_the_same_to_everybody(finding_list) {
			return;
		}
		let mut known = self.known();
		if known.len() >= MOST {
			known.clear();
		}
		let _: bool = known.insert(look);
	}

	pub(crate) fn contains(&self, look: &Look) -> bool {
		self.known().contains(look)
	}

	pub(crate) fn forget(&self) {
		self.known().clear();
	}

	fn known(&self) -> MutexGuard<'_, HashSet<Look>> {
		self.0.lock().unwrap_or_else(PoisonError::into_inner)
	}
}

impl Look {
	fn says_the_same_to_everybody(&self, finding_list: &[Finding]) -> bool {
		let is_opened = matches!(self.way, LookWay::Opens(_));
		let has_plain_findings = finding_list.iter().all(|finding| {
			is_seen(finding) || matches!(finding, Finding::Done(_) | Finding::Folder(_))
		});
		has_plain_findings
			&& finding_list.iter().any(|finding| {
				finding.has_moment(Moment::Absent)
					|| (is_opened && finding.has_moment(Moment::Read))
					|| (!is_opened && is_seen(finding))
			})
	}
}

const fn is_seen(finding: &Finding) -> bool {
	matches!(finding, Finding::Seen(..))
}
