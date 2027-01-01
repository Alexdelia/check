use std::collections::BTreeSet;

use once::Key;

use crate::{FailedUnit, Subject};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UnitEnd {
	Failed(FailedUnit),
	Passed {
		left_out_set: BTreeSet<Key>,
		subject: Subject,
	},
}
