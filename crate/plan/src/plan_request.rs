use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;

use capture::Capture;
use environment::Caller;
use jiff::Timestamp;
use setting::Stage;
use verdict::VerdictStore;
use workspace::Workspace;

#[derive(Clone, Copy)]
pub struct PlanRequest<'request> {
	pub caller: &'request Caller,
	pub capture: &'request dyn Capture,
	pub now: Timestamp,
	pub option: &'request PlanOption,
	pub store: &'request VerdictStore,
	pub workspace: &'request Workspace,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CheckChoice {
	#[default]
	Every,
	Format,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlanOption {
	pub choice: CheckChoice,
	pub force: bool,
	pub full: bool,
	pub name_list: Vec<String>,
	pub offline: bool,
	pub path_list: Vec<PathBuf>,
	pub skip_list: Vec<String>,
	pub stage: Stage,
}

impl PlanOption {
	pub(crate) const fn is_narrowed(&self) -> bool {
		!self.path_list.is_empty()
	}
}

impl Debug for PlanRequest<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("PlanRequest")
			.field("now", &self.now)
			.field("option", &self.option)
			.finish_non_exhaustive()
	}
}
