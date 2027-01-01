use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use tree::{ObjectId, Tree};

#[derive(Clone, Debug)]
pub struct BaseTree {
	pub commit: ObjectId,
	pub definition: BaseDefinition,
	pub name: String,
	pub path_set_map: BTreeMap<String, Arc<BTreeSet<PathBuf>>>,
	pub tree: Tree,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BaseDefinition {
	Changed(BTreeMap<String, String>),
	Same,
	Unknown,
}
