use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use capture::LocalFuture;
use finding::Finding;
use tokio::sync::OnceCell;

use crate::check_end::{CheckEnd, Verdict};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PrepareEnd {
	Changed,
	Failed(Finding, String),
	Left,
	Ready,
	Refused(String),
	Stopped,
}

pub(crate) trait PrepareStep {
	fn name(&self) -> &'static str;
	fn performed(&self) -> LocalFuture<'_, PrepareEnd>;
	fn place(&self) -> &Path;
}

#[derive(Debug, Default)]
struct Prepared {
	end: OnceCell<PrepareEnd>,
	is_told: Cell<bool>,
}

#[derive(Debug, Default)]
pub(crate) struct PrepareShare(RefCell<BTreeMap<(&'static str, PathBuf), Rc<Prepared>>>);

impl PrepareEnd {
	pub(crate) const fn is_ready(&self) -> bool {
		matches!(self, Self::Changed | Self::Ready)
	}
}

impl PrepareShare {
	pub(crate) fn ended<'call>(
		&'call self,
		step: &'call dyn PrepareStep,
	) -> LocalFuture<'call, PrepareEnd> {
		let prepared = self.prepared(step.name(), step.place());
		Box::pin(async move {
			prepared
				.end
				.get_or_init(async || step.performed().await)
				.await
				.clone()
		})
	}

	pub(crate) fn known(&self, name: &'static str, place: &Path) -> Option<PrepareEnd> {
		self.0
			.borrow()
			.get(&(name, place.to_path_buf()))?
			.end
			.get()
			.cloned()
	}

	fn prepared(&self, name: &'static str, place: &Path) -> Rc<Prepared> {
		Rc::clone(
			self.0
				.borrow_mut()
				.entry((name, place.to_path_buf()))
				.or_default(),
		)
	}

	pub(crate) fn refusal(&self, step: &dyn PrepareStep, end: &PrepareEnd) -> Option<CheckEnd> {
		match end {
			PrepareEnd::Changed | PrepareEnd::Left | PrepareEnd::Ready | PrepareEnd::Stopped => {
				None
			}
			PrepareEnd::Failed(finding, reason) => {
				let prepared = self.prepared(step.name(), step.place());
				Some(if prepared.is_told.replace(true) {
					CheckEnd::not_run(reason)
				} else {
					CheckEnd {
						finding_list: vec![finding.clone()],
						..CheckEnd::new(Verdict::Failed)
					}
				})
			}
			PrepareEnd::Refused(reason) => Some(CheckEnd::unprepared(reason)),
		}
	}
}
