use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::path::Path;

use capture::Captured;

use crate::nix_trace::{self, error_message};
use crate::shell_place::{ShellPlace, innermost_place};

const WITHOUT_NIX: &str = "`nix` is not on the PATH";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShellError {
	pub message: String,
	pub output: String,
	pub place: Option<ShellPlace>,
}

impl ShellError {
	pub(crate) fn at<C>(path: &Path, cause: C) -> Self
	where
		C: Display,
	{
		Self::new(&format!("{path}: {cause}", path = path.display()))
	}

	#[must_use]
	pub fn detail_list(&self) -> Vec<String> {
		nix_trace::detail_list(&self.output, |message| {
			lowercase_start(message) == self.message
		})
	}

	#[must_use]
	pub fn excerpt(&self) -> Vec<String> {
		self.place
			.as_ref()
			.map_or_else(Vec::new, |place| nix_trace::excerpt(&self.output, place))
	}

	pub(crate) fn failed(captured: &Captured, is_shell_started: bool, root: &Path) -> Self {
		let error_text = captured.error_text();
		let (message, place) = if is_shell_started {
			(hook_ending(captured.code, &error_text), None)
		} else {
			(
				nix_message(&error_text).unwrap_or_else(|| nix_ending(captured.code)),
				innermost_place(&error_text, root),
			)
		};
		Self {
			output: joined(&[&String::from_utf8_lossy(&captured.stdout), &error_text]),
			place,
			..Self::new(&message)
		}
	}

	#[must_use]
	pub fn is_without_nix(&self) -> bool {
		self.message == WITHOUT_NIX
	}

	pub(crate) fn new(message: &str) -> Self {
		Self {
			message: lowercase_start(&message.lines().collect::<Vec<_>>().join(" ")),
			output: String::new(),
			place: None,
		}
	}
}

impl Display for ShellError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.write_str(&self.message)
	}
}

impl Error for ShellError {}

fn hook_ending(code: Option<i32>, error_text: &str) -> String {
	let reason = error_text.lines().next_back().unwrap_or_default().trim();
	match code {
		Some(0) => {
			String::from("the shell hook ended the dev shell before its environment was read")
		}
		Some(failed) if reason.is_empty() => format!("the shell hook failed with code {failed}"),
		Some(failed) => format!("the shell hook failed with code {failed}: {reason}"),
		None => String::from("the shell hook was stopped by a signal"),
	}
}

fn joined(text_list: &[&str]) -> String {
	text_list
		.iter()
		.flat_map(|text| text.trim_end().lines())
		.collect::<Vec<_>>()
		.join("\n")
}

fn lowercase_start(message: &str) -> String {
	let mut letter_list = message.chars();
	match (letter_list.next(), letter_list.next()) {
		(Some(first), second) if !second.is_some_and(char::is_uppercase) => first
			.to_lowercase()
			.chain(message.chars().skip(1))
			.collect(),
		_ => message.to_owned(),
	}
}

fn nix_ending(code: Option<i32>) -> String {
	code.map_or_else(
		|| String::from("`nix develop` was stopped by a signal"),
		|ended| format!("`nix develop` exited with code {ended} before the dev shell started"),
	)
}

fn nix_message(error_text: &str) -> Option<String> {
	error_text
		.lines()
		.filter_map(error_message)
		.find(|message| !message.is_empty())
		.map(str::to_owned)
}
