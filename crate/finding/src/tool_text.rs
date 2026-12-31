use crate::ToolOutput;
use crate::byte_text::readable_owned;
use crate::plain_text::{plain_byte_list, plain_owned};
use crate::tool::Output;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ToolText {
	stderr: String,
	stdout: String,
}

impl ToolText {
	pub(crate) fn into_text(self) -> String {
		let Self { stderr, stdout } = self;
		let mut text = readable_owned(stdout);
		if !stderr.is_empty() {
			if text.is_empty() {
				text = readable_owned(stderr);
			} else {
				text.push('\n');
				text.push_str(&readable_owned(stderr));
			}
		}
		text.truncate(text.trim_end().len());
		text
	}

	#[must_use]
	pub fn new(stdout: Vec<u8>, stderr: Vec<u8>) -> Self {
		Self {
			stderr: plain_owned(stderr),
			stdout: plain_owned(stdout),
		}
	}

	pub(crate) fn output(&self) -> Output<'_> {
		Output {
			stderr: &self.stderr,
			stdout: &self.stdout,
		}
	}
}

impl From<ToolOutput<'_>> for ToolText {
	fn from(output: ToolOutput<'_>) -> Self {
		Self {
			stderr: plain_byte_list(output.stderr),
			stdout: plain_byte_list(output.stdout),
		}
	}
}
