use std::path::PathBuf;

use policy::is_plain_text;
use tree::ByteRule;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Unsettled {
	pub cause: UnsettledCause,
	pub name_list: Vec<String>,
	pub path: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnsettledCause {
	Encoded,
	Endless,
	Held,
	Lossy,
	NotText,
	Refused,
	VersionStore,
}

impl UnsettledCause {
	#[must_use]
	pub fn against_change(rule: Option<ByteRule>, content: &[u8]) -> Option<Self> {
		match rule {
			Some(ByteRule::Binary | ByteRule::Exact) => Some(Self::Held),
			Some(ByteRule::Encoded) => Some(Self::Encoded),
			Some(ByteRule::VersionStore) => Some(Self::VersionStore),
			None => (!is_plain_text(content)).then_some(Self::NotText),
		}
	}
}

impl Unsettled {
	#[must_use]
	pub fn message(&self) -> String {
		let name = self.name_list.join(", ");
		match self.cause {
			UnsettledCause::Encoded => {
				format!(
					"not repaired: git stores it in another encoding (working-tree-encoding) than {name} would write, correct it by hand or `exclude` it"
				)
			}
			UnsettledCause::Endless if self.name_list.len() > 1 => {
				format!("not repaired: {name} undo each other at every run")
			}
			UnsettledCause::Endless => {
				format!("not repaired: {name} changes its own result at every run")
			}
			UnsettledCause::Held => {
				format!(
					"not repaired: its git attribute -text keeps its bytes from {name}, correct it by hand or `exclude` it"
				)
			}
			UnsettledCause::Lossy => {
				format!("not repaired: content is lost after {name}")
			}
			UnsettledCause::NotText => {
				format!(
					"not repaired: {name} would change a file that is not UTF-8 or holds control characters"
				)
			}
			UnsettledCause::Refused => {
				format!("not repaired: the repaired content is refused by {name}")
			}
			UnsettledCause::VersionStore => {
				format!("not repaired: {name} would change the store of a version control system")
			}
		}
	}
}
