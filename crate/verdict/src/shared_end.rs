use finding::Finding;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SharedEnd {
	pub ended: Timestamp,
	pub finding_list: Vec<Finding>,
	pub state: SharedState,
	pub text: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SharedState {
	Broken(String),
	Failed,
	Passed,
}
