use std::fmt::{self, Display, Formatter};

use crate::Reason;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OnlySeen {
	pub cause: Box<Reason>,
	pub sight: Sight,
	pub way_out: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sight {
	Listed,
	LookedAt,
}

impl Display for OnlySeen {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		write!(
			f,
			"{cause}, only {sight}",
			cause = self.cause,
			sight = match self.sight {
				Sight::Listed => "listed",
				Sight::LookedAt => "looked at",
			}
		)
	}
}
