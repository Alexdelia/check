use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use setting::FileRule;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DeclaredInput {
	pub own_set: BTreeSet<PathBuf>,
	pub shared_set: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StepRead {
	pub named_set: BTreeSet<PathBuf>,
	pub read_set: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AuditResult {
	pub undeclared_set: BTreeSet<PathBuf>,
	pub unread_set: BTreeSet<PathBuf>,
}

impl AuditResult {
	pub(crate) fn of_recorded(self, counted: Option<&FileRule>) -> Self {
		Self {
			undeclared_set: BTreeSet::new(),
			unread_set: self
				.unread_set
				.into_iter()
				.filter(|path| counted.is_some_and(|rule| rule.selects_kept(path)))
				.collect(),
		}
	}
}

impl DeclaredInput {
	pub(crate) fn compared(&self, step_list: &[StepRead]) -> AuditResult {
		let mut undeclared_set = BTreeSet::new();
		let mut read_set: BTreeSet<&Path> = BTreeSet::new();
		for step in step_list {
			read_set.extend(step.read_set.iter().map(PathBuf::as_path));
			undeclared_set.extend(
				step.read_set
					.iter()
					.filter(|path| !self.covers(path, step))
					.cloned(),
			);
		}
		AuditResult {
			undeclared_set,
			unread_set: self
				.shared_set
				.union(&self.own_set)
				.filter(|path| !read_set.contains(path.as_path()))
				.cloned()
				.collect(),
		}
	}

	fn covers(&self, path: &Path, step: &StepRead) -> bool {
		self.shared_set.contains(path)
			|| (self.own_set.contains(path) && step.named_set.contains(path))
	}
}
