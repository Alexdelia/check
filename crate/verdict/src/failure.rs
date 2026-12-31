use finding::Finding;
use once::Key;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Failure {
	pub finding_list: Vec<Finding>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub group: Option<Key>,
	pub text: String,
}

impl Failure {
	pub(crate) fn is_of_the_machine(&self) -> bool {
		self.finding_list.iter().any(Finding::is_machine_failure)
	}
}
