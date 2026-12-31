use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct LeftOut {
	pub count: usize,
	pub is_cut: bool,
}

impl LeftOut {
	pub const NOTHING: Self = Self {
		count: 0,
		is_cut: false,
	};

	#[must_use]
	pub const fn is_nothing(&self) -> bool {
		self.count == 0 && !self.is_cut
	}

	#[must_use]
	pub fn message(&self) -> Option<String> {
		let Self { count, is_cut } = *self;
		match (count, is_cut) {
			(0, false) => None,
			(0, true) => {
				Some("only a part of the output was searched, all of it is in the log".to_owned())
			}
			(_, false) => Some(format!("+{count} more in the log")),
			(_, true) => Some(format!(
				"+{count} more in the log, only a part of it was searched"
			)),
		}
	}

	#[must_use]
	pub const fn with(self, other: Self) -> Self {
		Self {
			count: self.count.saturating_add(other.count),
			is_cut: self.is_cut || other.is_cut,
		}
	}
}
