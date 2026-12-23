use std::collections::BTreeMap;

use tree::{ObjectId, Tree};

#[derive(Clone, Debug)]
pub struct BaseTree {
	pub commit: ObjectId,
	pub definition: BaseDefinition,
	pub name: String,
	pub tree: Tree,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BaseDefinition {
	Changed(BTreeMap<String, String>),
	Same,
	Unknown,
}
