use std::path::Path;

use finding::Finding;

use crate::convention::Convention;
use crate::file_state::FileState;
use crate::line_ending::{GivenEnding, LineEnding};
use crate::trait_set::TraitSet;
use crate::violation::Violation;
use crate::{
	ascii_only, byte_order_mark, commit_message, executable, file_size, final_newline, large_file,
	line_ending, link, merge_conflict, no_comment, no_lint_suppression, no_node, no_unsafe,
	portable_name, private_key, prohibited_pattern, sorted, syntax, trailing_space,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Policy {
	AsciiOnly,
	ByteOrderMark,
	CommitMessage(CommitMessage),
	Executable { shebang: bool },
	FileName,
	FileSize { limit: usize },
	FinalNewline,
	LargeFile { limit: u64 },
	LineEnding { ending: Option<LineEnding> },
	Link,
	MergeConflict,
	NoComment,
	NoLintSuppression,
	NoNode,
	NoUnsafe,
	Pattern(ProhibitedPattern),
	PrivateKey,
	Sorted,
	Syntax,
	TrailingSpace,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommitMessage {
	pub ascii: bool,
	pub body: bool,
	pub convention: Option<Convention>,
	pub limit: usize,
	pub pattern: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProhibitedPattern {
	pub message: Option<String>,
	pub pattern: String,
}

impl Policy {
	#[must_use]
	pub const fn by_name(&self) -> bool {
		matches!(*self, Self::FileName | Self::Link)
	}

	#[must_use]
	pub fn judge(&self, path: &Path, content: &[u8], state: &FileState) -> Vec<Finding> {
		self.violation_list(path, content, state)
			.into_iter()
			.map(|violation| violation.finding(path, self.name()))
			.collect()
	}

	#[must_use]
	pub const fn name(&self) -> &'static str {
		self.trait_set().name
	}

	#[must_use]
	pub fn repair(&self, path: &Path, content: &[u8], state: &FileState) -> Option<Vec<u8>> {
		if let Self::LineEnding { ending } = *self {
			line_ending::repair(path, content, GivenEnding::of(ending, state))
		} else if matches!(*self, Self::ByteOrderMark) {
			byte_order_mark::repair(content)
		} else if matches!(*self, Self::FinalNewline) {
			final_newline::repair(path, content)
		} else if matches!(*self, Self::Sorted) {
			sorted::repair(path, content)
		} else if matches!(*self, Self::TrailingSpace) {
			trailing_space::repair(path, content)
		} else {
			None
		}
	}

	#[must_use]
	pub const fn repairs(&self) -> bool {
		self.trait_set().repairs
	}

	#[must_use]
	pub const fn text_only(&self) -> bool {
		self.trait_set().text_only
	}

	const fn trait_set(&self) -> TraitSet {
		match *self {
			Self::AsciiOnly => TraitSet::text("ascii-only", 1),
			Self::ByteOrderMark => TraitSet::text("byte-order-mark", 1).repairing(),
			Self::CommitMessage(_) => TraitSet::text("commit-message", 2).with_binary(),
			Self::Executable { shebang: _shebang } => TraitSet::text("executable", 1),
			Self::FileName => TraitSet::text("file-name", 1).with_binary(),
			Self::FileSize { limit: _limit } => TraitSet::text("file-size", 1),
			Self::FinalNewline => TraitSet::text("final-newline", 2).repairing(),
			Self::LargeFile { limit: _limit } => TraitSet::text("large-file", 1).with_binary(),
			Self::LineEnding { ending: _ending } => TraitSet::text("line-ending", 1).repairing(),
			Self::Link => TraitSet::text("link", 1).with_binary(),
			Self::MergeConflict => TraitSet::text("merge-conflict", 1),
			Self::NoComment => TraitSet::text("no-comment", 2).with_binary(),
			Self::NoLintSuppression => TraitSet::text("no-lint-suppression", 2).with_binary(),
			Self::NoNode => TraitSet::text("no-node", 1).with_binary(),
			Self::NoUnsafe => TraitSet::text("no-unsafe", 2).with_binary(),
			Self::Pattern(_) => TraitSet::text("pattern", 1),
			Self::PrivateKey => TraitSet::text("private-key", 2),
			Self::Sorted => TraitSet::text("sorted", 1).repairing(),
			Self::Syntax => TraitSet::text("syntax", 2).with_binary(),
			Self::TrailingSpace => TraitSet::text("trailing-space", 2).repairing(),
		}
	}

	#[must_use]
	pub const fn version(&self) -> u32 {
		self.trait_set().version
	}

	fn violation_list(&self, path: &Path, content: &[u8], state: &FileState) -> Vec<Violation> {
		match self.clone() {
			Self::AsciiOnly => ascii_only::judge(path, content),
			Self::ByteOrderMark => byte_order_mark::judge(content),
			Self::CommitMessage(rule) => commit_message::judge(content, &rule, &state.message),
			Self::Executable { shebang } => {
				executable::judge(content, state.is_executable, shebang)
			}
			Self::FileName => portable_name::judge(path, state),
			Self::FileSize { limit } => file_size::judge(path, content, limit),
			Self::FinalNewline => final_newline::judge(path, content),
			Self::LargeFile { limit } => large_file::judge(content, limit),
			Self::LineEnding { ending } => {
				line_ending::judge(path, content, GivenEnding::of(ending, state))
			}
			Self::Link => link::judge(state),
			Self::MergeConflict => merge_conflict::judge(path, content),
			Self::NoComment => no_comment::judge(path, content),
			Self::NoLintSuppression => no_lint_suppression::judge(path, content),
			Self::NoNode => no_node::judge(path, content),
			Self::NoUnsafe => no_unsafe::judge(path, content),
			Self::Pattern(prohibited) => prohibited_pattern::judge(content, &prohibited),
			Self::PrivateKey => private_key::judge(content),
			Self::Sorted => sorted::judge(path, content),
			Self::Syntax => syntax::judge(path, content),
			Self::TrailingSpace => trailing_space::judge(path, content),
		}
	}
}
