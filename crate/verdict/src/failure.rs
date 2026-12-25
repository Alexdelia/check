use finding::Finding;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Failure {
	pub finding_list: Vec<Finding>,
	pub text: String,
}
