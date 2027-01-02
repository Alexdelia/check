use std::collections::BTreeSet;
use std::time::Duration;

use once::Key;

use crate::{FailedUnit, Failure, Subject};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UnitEnd {
	Failed(FailedUnit),
	Named(NamedEnd),
	Passed {
		left_out_set: BTreeSet<Key>,
		subject: Subject,
	},
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NamedEnd {
	pub duration: Duration,
	pub failure: Option<Failure>,
	pub is_retried: bool,
	pub name: String,
}
