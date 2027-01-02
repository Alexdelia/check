use std::sync::Arc;

use finding::{Finding, Guess, Unread};
use verdict::{Breakage, JudgeEnd};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Answer {
	pub code: i32,
	pub finding_list: Vec<Finding>,
	pub guess: Arc<Guess>,
	pub passed: bool,
	pub text: String,
	pub unread: Option<Unread>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CallEnd {
	Broken(Breakage),
	Judged(Answer),
	Stopped,
	TimedOut,
}

impl Answer {
	pub(crate) fn nothing() -> Self {
		Self {
			code: 0,
			finding_list: Vec::new(),
			guess: Arc::default(),
			passed: true,
			text: String::new(),
			unread: None,
		}
	}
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
