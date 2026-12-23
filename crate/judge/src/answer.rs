use finding::Finding;
use verdict::{Breakage, JudgeEnd};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Answer {
	pub code: i32,
	pub finding_list: Vec<Finding>,
	pub passed: bool,
	pub text: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CallEnd {
	Broken(Breakage),
	Judged(Answer),
	Stopped,
	TimedOut,
}

impl CallEnd {
	pub(crate) fn halt(self) -> Result<JudgeEnd, Answer> {
		match self {
			Self::Broken(breakage) => Ok(JudgeEnd::Broken(breakage)),
			Self::Judged(answer) => Err(answer),
			Self::Stopped => Ok(JudgeEnd::Stopped),
			Self::TimedOut => Ok(JudgeEnd::TimedOut),
		}
	}
}
