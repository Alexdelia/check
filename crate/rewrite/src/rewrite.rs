use verdict::Judgment;

use crate::FileChange;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Rewrite {
	pub change_list: Vec<FileChange>,
	pub judgment: Judgment,
}
