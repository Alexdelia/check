use capture::Captured;

use crate::TestReport;

#[derive(Clone, Debug, PartialEq)]
pub enum TestEnd {
	Broken { message: String, text: String },
	Judged(TestReport),
	Stopped,
	TimedOut { text: String },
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
