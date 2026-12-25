use crate::Failure;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Recall {
	Expired,
	Failed(Failure),
	Passed,
	Unknown,
}
