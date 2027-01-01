use regex::{Captures, Regex};

pub(crate) struct Matcher(Option<Regex>);

impl Matcher {
	pub(crate) fn capture<'text>(&self, text: &'text str) -> Option<Captures<'text>> {
		self.0.as_ref()?.captures(text)
	}

	pub(crate) fn fits(&self, text: &str) -> bool {
		self.0.as_ref().is_some_and(|regex| regex.is_match(text))
	}

	pub(crate) fn new(pattern: &str) -> Self {
		Self(Regex::new(pattern).ok())
	}

	pub(crate) fn replace(&self, text: &str, replacement: &str) -> String {
		self.0.as_ref().map_or_else(
			|| text.to_owned(),
			|regex| regex.replace_all(text, replacement).into_owned(),
		)
	}
}

pub(crate) fn group<'text>(captures: &Captures<'text>, name: &str) -> Option<&'text str> {
	captures
		.name(name)
		.map(|found| found.as_str())
		.filter(|text| !text.is_empty())
}

pub(crate) fn number(captures: &Captures<'_>, name: &str) -> Option<u32> {
	group(captures, name)
		.and_then(|digits| digits.parse().ok())
		.filter(|position| *position > 0)
}
