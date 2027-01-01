use capture::Captured;
use finding::Finding;

use crate::{TestReport, UnfinishedTest};

#[derive(Clone, Debug, PartialEq)]
pub enum TestEnd {
	Broken { message: String, text: String },
	Judged(TestReport),
	Stopped(UnfinishedTest),
	TimedOut(UnfinishedTest),
}

impl TestEnd {
	pub(crate) fn with_finding_list(self, finding_list: Vec<Finding>) -> Self {
		let known = |unfinished| UnfinishedTest {
			finding_list,
			..unfinished
		};
		match self {
			Self::Stopped(unfinished) => Self::Stopped(known(unfinished)),
			Self::TimedOut(unfinished) => Self::TimedOut(known(unfinished)),
			Self::Broken { message, text } => Self::Broken { message, text },
			Self::Judged(report) => Self::Judged(report),
		}
	}
}

pub(crate) type Halted<T> = Result<T, Box<TestEnd>>;

pub(crate) fn broken<M, T>(message: M, text: T) -> Box<TestEnd>
where
	M: Into<String>,
	T: Into<String>,
{
	Box::new(TestEnd::Broken {
		message: message.into(),
		text: text.into(),
	})
}

pub(crate) fn output_text(captured: &Captured) -> String {
	[captured.text(), captured.error_text()]
		.into_iter()
		.filter(|text| !text.is_empty())
		.collect::<Vec<_>>()
		.join("\n")
}
