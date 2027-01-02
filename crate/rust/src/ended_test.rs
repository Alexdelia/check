use std::time::Duration;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EndedTest {
	pub duration: Duration,
	pub has_failed: bool,
	pub is_retried: bool,
	pub name: String,
}
