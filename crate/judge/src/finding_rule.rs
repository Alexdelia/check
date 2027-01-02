use std::path::{Component, Path};

use finding::{Finding, Severity};

#[derive(Clone, Copy, Debug)]
pub(crate) struct FindingRule {
	pub reads_tap: bool,
	pub warning_fails: bool,
}

impl FindingRule {
	pub(crate) const fn fails(self, finding: &Finding) -> bool {
		match finding.severity {
			Severity::Error => true,
			Severity::Info => false,
			Severity::Warning => self.warning_fails,
		}
	}

	pub(crate) fn proves(self, finding: &Finding) -> bool {
		self.fails(finding) && has_project_path(finding)
	}
}

pub(crate) fn has_project_path(finding: &Finding) -> bool {
	finding.path.as_deref().is_some_and(is_inside)
}

fn is_inside(path: &Path) -> bool {
	matches!(
		path.components().next(),
		Some(Component::CurDir | Component::Normal(_))
	)
}

pub(crate) fn strongest(finding_list: &[Finding]) -> Option<Severity> {
	let has = |severity| {
		finding_list
			.iter()
			.any(|finding| finding.severity == severity)
	};
	[Severity::Error, Severity::Warning, Severity::Info]
		.into_iter()
		.find(|severity| has(*severity))
}
