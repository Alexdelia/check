const FAILED_LIST: &[&str] = &[
	"broken", "error", "errored", "fail", "failed", "failure", "invalid", "ko",
];
const PASSED_LIST: &[&str] = &["ok", "pass", "passed", "skipped", "success"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum State {
	Failed,
	Passed,
}

impl State {
	pub(crate) fn of(text: &str) -> Option<Self> {
		let word = text.trim().to_ascii_lowercase();
		if FAILED_LIST.contains(&word.as_str()) {
			return Some(Self::Failed);
		}
		PASSED_LIST.contains(&word.as_str()).then_some(Self::Passed)
	}

	pub(crate) fn worse(one: Option<Self>, other: Option<Self>) -> Option<Self> {
		if [one, other].contains(&Some(Self::Failed)) {
			Some(Self::Failed)
		} else {
			one.or(other)
		}
	}
}
