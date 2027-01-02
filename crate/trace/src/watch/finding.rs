use once::ContentHash;
use tree::Stamp;

use crate::action::{Action, ActionKind};
use crate::first_use::FirstUse;
use crate::path_use::Moment;
use crate::unseen::Unseen;
use crate::watch::changed::Changed;
use crate::watch::doubt::Doubt;

const TERMINAL: &[u8] = b"/ptmx";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Listing {
	pub descriptor: i32,
	pub folder: Vec<u8>,
	pub is_begun: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Finding {
	Changed(Changed),
	Counted(Vec<u8>),
	Document(Vec<u8>),
	Done(Action),
	Doubt(Doubt),
	Folder(Vec<u8>),
	HandedOver(Vec<u8>, Stamp),
	Listed(Listing),
	Listing(Vec<u8>, ContentHash),
	Named(Vec<u8>, FirstUse),
	NewSession(u32),
	OtherView(&'static str),
	Seen(Vec<u8>, Stamp),
	Unseen(Unseen),
}

impl Finding {
	pub(crate) fn has_moment(&self, moment: Moment) -> bool {
		let Self::Done(action) = self else {
			return false;
		};
		matches!(action.kind, ActionKind::Note(known, _) if known == moment)
	}

	pub(crate) fn opens_a_terminal(&self) -> bool {
		match self {
			Self::Done(action) => action.path.ends_with(TERMINAL),
			Self::Doubt(doubt) => doubt
				.done
				.iter()
				.any(|action| action.path.ends_with(TERMINAL)),
			Self::Named(path, _) | Self::Seen(path, _) => path.ends_with(TERMINAL),
			Self::Changed(_)
			| Self::Counted(_)
			| Self::Document(_)
			| Self::Folder(_)
			| Self::HandedOver(..)
			| Self::Listed(_)
			| Self::Listing(..)
			| Self::NewSession(_)
			| Self::OtherView(_)
			| Self::Unseen(_) => false,
		}
	}

	pub(crate) fn unseen_behind(name: &str) -> Unseen {
		Unseen::NotFollowed(format!("`{name}` changed what a path means"))
	}
}
