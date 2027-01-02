use crate::line::{Line, line_list};

const SCISSORS: &[u8] = b" ------------------------ >8 ------------------------";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageCleanup {
	Comment,
	Nothing,
	Scissors,
	Space,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageForm {
	pub cleanup: MessageCleanup,
	pub comment: Vec<u8>,
	pub is_edited: bool,
}

impl Default for MessageForm {
	fn default() -> Self {
		Self {
			cleanup: MessageCleanup::Comment,
			comment: b"#".to_vec(),
			is_edited: true,
		}
	}
}

impl MessageForm {
	fn cuts_at(&self, body: &[u8]) -> bool {
		self.is_edited
			&& body
				.strip_prefix(self.comment.as_slice())
				.is_some_and(|rest| rest == SCISSORS)
	}

	pub(crate) fn digest(&self) -> Vec<u8> {
		let cleanup = match self.cleanup {
			MessageCleanup::Comment => "comment",
			MessageCleanup::Nothing => "nothing",
			MessageCleanup::Scissors => "scissors",
			MessageCleanup::Space => "space",
		};
		[
			cleanup.as_bytes(),
			if self.is_edited { b" edited " } else { b" " },
			&self.comment,
		]
		.concat()
	}

	fn drops(&self, body: &[u8]) -> bool {
		self.cleanup == MessageCleanup::Comment
			&& !self.comment.is_empty()
			&& body.starts_with(&self.comment)
	}

	pub(crate) fn kept_list<'content>(
		&self,
		content: &'content [u8],
	) -> impl Iterator<Item = Line<'content>> {
		let keeps_space = self.cleanup == MessageCleanup::Nothing;
		line_list(content)
			.take_while(|line| !self.cuts_at(line.body))
			.filter(|line| !self.drops(line.body))
			.map(|line| Line {
				body: line.body.trim_ascii_end(),
				..line
			})
			.skip_while(move |line| !keeps_space && line.body.is_empty())
	}
}
