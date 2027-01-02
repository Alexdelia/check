#[derive(Clone, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub struct TestCall {
	pub added_option: Option<String>,
	pub word_list: Vec<String>,
}
