use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StepRecord {
	pub argv: String,
	pub duration: Duration,
	pub end: String,
	pub folder: PathBuf,
	pub is_over_limit: bool,
}
