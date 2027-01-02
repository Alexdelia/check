use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tree::Stamp;

use crate::Access;
use crate::listing::NameList;
use crate::stored_path::StoredPath;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Fingerprint {
	pub access: Access,
	pub link: Option<PathBuf>,
	pub state: State,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
	Absent,
	Content(String),
	Folder,
	Link,
	Listing(NameList),
	ProgramContent(u32, String),
	Refused,
	Repository(String),
	Special,
	Store(StoredPath),
	Unreadable,
	UnreadableFile(Stamp),
	UnreadableFolder(u32),
}

impl Fingerprint {
	pub(crate) fn answers(&self) -> bool {
		if matches!(self.state, State::Repository(_)) {
			return true;
		}
		match self.access {
			Access::Absent => self.state == State::Absent,
			Access::List => matches!(self.state, State::Listing(_) | State::Store(_)),
			Access::Read => self.state != State::Absent && !self.state.is_unreadable(),
			Access::Stat => self.link.is_some() || self.state != State::Absent,
		}
	}

	pub(crate) fn fuller<'seen>(&'seen self, other: &'seen Self) -> Option<&'seen Self> {
		if self.holds(other) {
			return Some(self);
		}
		if (self.state == State::Absent) != (other.state == State::Absent) {
			return None;
		}
		if self.access == other.access {
			let is_same_link = self.link == other.link;
			return match (&self.state, &other.state) {
				(State::Link, _) if is_same_link => Some(other),
				(_, State::Link) if is_same_link => Some(self),
				_ => None,
			};
		}
		Some(if self.access.stronger(other.access) == self.access {
			self
		} else {
			other
		})
	}

	pub(crate) fn holds(&self, now: &Self) -> bool {
		let is_nothing_again =
			self.access == Access::Absent && now.link.is_none() && now.state == State::Absent;
		is_nothing_again || now == self || self.lists_the_same(now)
	}

	pub(crate) const fn is_listing(&self) -> bool {
		matches!(self.access, Access::List) || matches!(self.state, State::Listing(_))
	}

	pub(crate) fn is_program_text(&self) -> bool {
		self.access == Access::Read && matches!(self.state, State::ProgramContent(..))
	}

	fn lists_the_same(&self, now: &Self) -> bool {
		let (State::Listing(known), State::Listing(found)) = (&self.state, &now.state) else {
			return false;
		};
		self.access == now.access && self.link == now.link && known.whole == found.whole
	}

	pub(crate) const fn new(access: Access, state: State) -> Self {
		Self {
			access,
			link: None,
			state,
		}
	}
}

impl State {
	pub(crate) const fn is_unreadable(&self) -> bool {
		matches!(
			self,
			Self::Unreadable | Self::UnreadableFile(_) | Self::UnreadableFolder(_)
		)
	}
}
