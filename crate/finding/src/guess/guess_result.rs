use crate::{Finding, LeftOut};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Guess {
	pub finding_list: Vec<Finding>,
	pub is_whole: bool,
	pub left_out: LeftOut,
}
