use tree::Stamp;

use crate::action::{Action, ActionKind};
use crate::first_use::FirstUse;
use crate::name_table::NameTable;
use crate::path_use::Moment;
use crate::test_call::TestCall;
use crate::unseen::Unseen;
use crate::watch::changed::Changed;
use crate::watch::doubt::Doubt;

const CHANGED_BY_THE_TRACER: &str = "the tracer changed what a program of it could do";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Listing {
	pub descriptor: i32,
	pub folder: Vec<u8>,
	pub is_begun: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Finding {
	Adopter,
	Changed(Changed),
	Counted(Vec<u8>),
	Document(Vec<u8>),
	Done(Action),
	Doubt(Doubt),
	Folder(Vec<u8>),
	HandedOver(Vec<u8>, Stamp),
	Listed(Listing),
	Listing(Vec<u8>, NameTable),
	Named(Vec<u8>, FirstUse),
	NewSession(u32),
	OtherView(&'static str),
	Seen(Vec<u8>, Stamp),
	Socket { is_own: bool, name: Vec<u8> },
	TestCall(TestCall),
	Unseen(Unseen),
}

impl Finding {
	pub(crate) fn first_use(&self) -> Option<(&[u8], FirstUse)> {
		if let Self::Seen(path, stamp) = self {
			return Some((path, FirstUse::of_file(*stamp)));
		}
		let Self::Named(path, first) = self else {
			return None;
		};
		Some((path, *first))
	}

	pub(crate) fn has_moment(&self, moment: Moment) -> bool {
		let Self::Done(action) = self else {
			return false;
		};
		matches!(action.kind, ActionKind::Note(known, _) if known == moment)
	}

	pub(crate) const fn is_about_privilege(&self) -> bool {
		matches!(
			self,
			Self::Changed(Changed::AnyPrivilege | Changed::Privilege(_))
		)
	}

	pub(crate) fn lasting(&self) -> Option<Unseen> {
		if let Self::OtherView(name) = self {
			return Some(Self::unseen_behind(name));
		}
		matches!(self, Self::Changed(_))
			.then(|| Unseen::NotFollowed(CHANGED_BY_THE_TRACER.to_owned()))
	}

	pub(crate) fn unseen_behind(name: &str) -> Unseen {
		Unseen::NotFollowed(format!("`{name}` changed what a path means"))
	}
}
