use std::time::Duration;

use plan::PlanOption;
use workspace::OpenRequest;

use crate::run_cut::CutRule;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunRequest {
	pub fix: bool,
	pub open: OpenRequest,
	pub option: PlanOption,
	pub run: RunOption,
	pub typed: TypedScope,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RunOption {
	pub cut: CutRule,
	pub job_count: Option<u32>,
	pub output: Output,
	pub timeout: Option<Duration>,
	pub verbose: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TypedScope {
	pub file_list: Vec<String>,
	pub has_stage: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Output {
	Json,
	Plan {
		json: bool,
	},
	#[default]
	Report,
}
