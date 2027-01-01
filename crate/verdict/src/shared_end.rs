use std::time::Duration;

use finding::{Finding, LeftOut};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SharedEnd {
	pub ended: Timestamp,
	pub finding_list: Vec<Finding>,
	#[serde(default, skip_serializing_if = "LeftOut::is_nothing")]
	pub left_out: LeftOut,
	#[serde(default)]
	pub limit: Option<Duration>,
	pub state: SharedState,
	pub text: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SharedState {
	Broken(String),
	Failed,
	Passed,
}

impl SharedEnd {
	#[must_use]
	pub fn holds_for(&self, limit: Duration) -> bool {
		self.limit.is_none_or(|known| limit <= known)
	}
}
