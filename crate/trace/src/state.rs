use std::path::PathBuf;

use once::ContentHash;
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
	KnownListing(ContentHash),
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
		let is_same = match (&self.state, &now.state) {
			(State::Listing(known), State::Listing(found)) => known.whole == found.whole,
			(State::Listing(known), State::KnownListing(found)) => known.known == *found,
			_ => false,
		};
		is_same && self.access == now.access && self.link == now.link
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
