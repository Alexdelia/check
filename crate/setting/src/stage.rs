use std::cmp::Ordering;

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
	Commit,
	Manual,
	Message,
	Push,
}

impl Stage {
	const fn rank(self) -> u8 {
		match self {
			Self::Commit => 0,
			Self::Push => 1,
			Self::Manual => 2,
			Self::Message => 3,
		}
	}
}

impl Ord for Stage {
	fn cmp(&self, other: &Self) -> Ordering {
		self.rank().cmp(&other.rank())
	}
}

impl PartialOrd for Stage {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}
