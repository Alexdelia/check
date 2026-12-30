use std::collections::BTreeSet;

use jiff::Timestamp;
use once::Key;
use tree::Tree;
use verdict::{Subject, VerdictStore};
use workspace::View;

#[derive(Clone, Copy, Debug)]
pub struct RenewalRequest<'run> {
	pub before: &'run Tree,
	pub now: Timestamp,
	pub store: Option<&'run VerdictStore>,
	pub subject_set: &'run BTreeSet<Subject>,
	pub trusted_set: Option<&'run BTreeSet<Key>>,
	pub view: &'run View<'run>,
}

impl RenewalRequest<'_> {
	pub(crate) fn is_new(&self, subject: &Subject) -> bool {
		match subject {
			Subject::Directory(folder) => {
				!self.before.iter().any(|(path, _)| path.starts_with(folder))
			}
			Subject::File(path) => !self.before.contains(path),
			Subject::Project => false,
		}
	}

	pub(crate) fn trusts(&self, unit: &Key) -> bool {
		self.trusted_set.is_none_or(|known| known.contains(unit))
	}
}
