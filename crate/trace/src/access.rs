use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
	Absent,
	List,
	Read,
	Stat,
}

impl Access {
	const fn strength(self) -> u8 {
		match self {
			Self::Absent => 0,
			Self::Stat => 1,
			Self::Read => 2,
			Self::List => 3,
		}
	}

	#[must_use]
	pub const fn stronger(self, other: Self) -> Self {
		if self.strength() < other.strength() {
			other
		} else {
			self
		}
	}

	pub(crate) const fn through_link(self) -> Self {
		match self {
			Self::Absent => Self::Stat,
			Self::List | Self::Read | Self::Stat => self,
		}
	}
}
