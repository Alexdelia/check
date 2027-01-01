use finding::Finding;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct UnfinishedTest {
	pub finding_list: Vec<Finding>,
	pub text: String,
}
