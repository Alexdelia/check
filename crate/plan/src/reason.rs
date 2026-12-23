use std::fmt::{self, Display, Formatter};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reason {
	Expired,
	FailedBefore,
	File { more: usize, path: String },
	Forced,
	New,
	Part { more: usize, name: String },
}

impl Display for Reason {
	fn fmt(&self, _f: &mut Formatter<'_>) -> fmt::Result {
		unimplemented!()
	}
}
