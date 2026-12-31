use crate::{FailedUnit, Subject};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UnitEnd {
	Failed(FailedUnit),
	Passed(Subject),
}
