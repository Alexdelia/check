#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct JudgeProgress {
	pub done: u64,
	pub failed: u64,
	pub kept: u64,
	pub total: u64,
}
