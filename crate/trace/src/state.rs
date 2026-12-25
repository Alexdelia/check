use std::path::PathBuf;

use once::ContentHash;
use serde::{Deserialize, Serialize};

use crate::Access;
use crate::stamp::Stamp;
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
	File(Stamp),
	Folder,
	Listing(ContentHash),
	Program(Stamp),
	ProgramContent(String),
	Refused,
	Special,
	Store(StoredPath),
}

impl Fingerprint {
	pub(crate) fn answers(&self) -> bool {
		match self.access {
			Access::Absent => self.state == State::Absent,
			Access::List => matches!(self.state, State::Listing(_) | State::Store(_)),
			Access::Read => !matches!(self.state, State::Absent | State::Refused),
			Access::Stat => self.link.is_some() || self.state != State::Absent,
		}
	}

	pub(crate) fn holds(&self, now: &Self) -> bool {
		let is_nothing_again = self.access == Access::Absent && now.state == State::Absent;
		is_nothing_again || now == self
	}

	pub(crate) const fn is_listing(&self) -> bool {
		matches!(self.access, Access::List) || matches!(self.state, State::Listing(_))
	}

	pub(crate) fn is_program_text(&self) -> bool {
		self.access == Access::Read && matches!(self.state, State::ProgramContent(_))
	}

	pub(crate) const fn new(access: Access, state: State) -> Self {
		Self {
			access,
			link: None,
			state,
		}
	}
}
