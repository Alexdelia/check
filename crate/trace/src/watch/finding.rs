use crate::action::Action;
use crate::unseen::Unseen;
use crate::watch::changed::Changed;
use crate::watch::doubt::Doubt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Finding {
	Changed(Changed),
	Done(Action),
	Doubt(Doubt),
	Folder(Vec<u8>),
	NewSession(u32),
	OtherView(&'static str),
	Socket { is_own: bool, name: Vec<u8> },
	Unseen(Unseen),
}
