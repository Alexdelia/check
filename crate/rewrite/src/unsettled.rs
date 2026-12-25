use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Unsettled {
	pub cause: UnsettledCause,
	pub name_list: Vec<String>,
	pub path: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnsettledCause {
	Endless,
	Lossy,
	Refused,
}

impl Unsettled {
	#[must_use]
	pub fn message(&self) -> String {
		let name = self.name_list.join(", ");
		match self.cause {
			UnsettledCause::Endless if self.name_list.len() > 1 => {
				format!("not repaired: {name} undo each other at every run")
			}
			UnsettledCause::Endless => {
				format!("not repaired: {name} changes its own result at every run")
			}
			UnsettledCause::Lossy => {
				format!("not repaired: content is lost after {name}")
			}
			UnsettledCause::Refused => {
				format!("not repaired: the repaired content is refused by {name}")
			}
		}
	}
}
