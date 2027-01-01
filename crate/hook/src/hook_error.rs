use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::path::Path;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HookError {
	pub help: Option<String>,
	pub is_of_setting: bool,
	pub message: String,
}

impl HookError {
	pub(crate) fn at<C>(path: &Path, cause: C) -> Self
	where
		C: Display,
	{
		Self::new(&format!("{path}: {cause}", path = path.display()))
	}

	pub(crate) fn new(message: &str) -> Self {
		Self {
			message: one_line(message),
			..Self::default()
		}
	}

	pub(crate) fn of_setting(self) -> Self {
		Self {
			is_of_setting: true,
			..self
		}
	}

	pub(crate) fn with_help(self, help: &str) -> Self {
		Self {
			help: Some(one_line(help)).filter(|line| !line.is_empty()),
			..self
		}
	}
}

impl Display for HookError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.write_str(&self.message)
	}
}

impl Error for HookError {}

fn one_line(text: &str) -> String {
	text.lines()
		.map(str::trim)
		.filter(|line| !line.is_empty())
		.collect::<Vec<_>>()
		.join(" ")
}
