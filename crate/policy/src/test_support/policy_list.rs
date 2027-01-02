use crate::{CommitMessage, Convention, Policy, ProhibitedPattern};

pub(crate) fn policy_list() -> Vec<Policy> {
	vec![
		Policy::AsciiOnly,
		Policy::ByteOrderMark,
		Policy::CommitMessage(CommitMessage {
			ascii: true,
			body: false,
			convention: Some(Convention::default()),
			limit: 80,
			pattern: Some("^[a-z]+: ".to_owned()),
		}),
		Policy::Executable { shebang: true },
		Policy::FileName,
		Policy::FileSize { limit: 2 },
		Policy::FinalNewline,
		Policy::LargeFile { limit: 8 },
		Policy::LineEnding { ending: None },
		Policy::Link,
		Policy::MergeConflict,
		Policy::NoComment,
		Policy::NoLintSuppression,
		Policy::NoNode,
		Policy::NoUnsafe,
		Policy::Pattern(ProhibitedPattern {
			message: None,
			pattern: r"\ba+$".to_owned(),
		}),
		Policy::PrivateKey,
		Policy::Sorted,
		Policy::Syntax,
		Policy::TrailingSpace,
	]
}
