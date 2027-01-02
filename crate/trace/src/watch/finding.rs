use tree::Stamp;

use crate::action::{Action, ActionKind};
use crate::first_use::FirstUse;
use crate::name_table::NameTable;
use crate::path_use::Moment;
use crate::test_call::TestCall;
use crate::unseen::Unseen;
use crate::watch::changed::Changed;
use crate::watch::doubt::Doubt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Finding {
	Changed(Changed),
	Done(Action),
	Doubt(Doubt),
	Folder(Vec<u8>),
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
	pub(crate) fn has_moment(&self, moment: Moment) -> bool {
		let Self::Done(action) = self else {
			return false;
		};
		[false, true]
			.map(|follows| ActionKind::Note { follows, moment })
			.contains(&action.kind)
	}
}
