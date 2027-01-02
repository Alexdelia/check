use std::ffi::OsStr;

const DIVIDED: &str = "divided";
const MARKED: &str = "marked";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Extent {
	Divided,
	Marked,
	#[default]
	Usual,
}

impl Extent {
	pub(crate) fn read(word: &OsStr) -> Option<Self> {
		[Self::Divided, Self::Marked]
			.into_iter()
			.find(|extent| extent.word().is_some_and(|known| word == known))
	}

	pub(crate) const fn word(self) -> Option<&'static str> {
		match self {
			Self::Divided => Some(DIVIDED),
			Self::Marked => Some(MARKED),
			Self::Usual => None,
		}
	}
}
