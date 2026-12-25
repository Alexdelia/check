use crate::{Failure, Subject};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Judgment {
	pub end: JudgeEnd,
	pub failed_list: Vec<FailedUnit>,
	pub note: Option<String>,
	pub passed_list: Vec<Subject>,
	pub text: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum JudgeEnd {
	Broken(Breakage),
	Judged,
	Stopped,
	TimedOut,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Breakage {
	pub help: Option<String>,
	pub message: String,
	pub missing_program: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailedUnit {
	pub failure: Failure,
	pub is_proven: bool,
	pub subject: Subject,
}

impl Judgment {
	#[must_use]
	pub fn passed(&self) -> bool {
		self.end == JudgeEnd::Judged && self.failed_list.is_empty()
	}
}
