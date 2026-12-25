use crate::SettingError;
use crate::entry::Entry;

const EXPECTED: &str = "a list of patterns or \"recorded\"";
const RECORDED: &str = "recorded";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum InputValue {
	Pattern(Vec<String>),
	Recorded,
}

impl InputValue {
	pub(crate) fn pattern_list(&self) -> &[String] {
		match self {
			Self::Pattern(pattern_list) => pattern_list,
			Self::Recorded => &[],
		}
	}

	pub(crate) fn read(entry: &Entry<'_>) -> Result<Self, SettingError> {
		if entry.value.get_ref().as_str() == Some(RECORDED) {
			return Ok(Self::Recorded);
		}
		entry.pattern_list(EXPECTED).map(Self::Pattern)
	}
}
