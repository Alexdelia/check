use crate::{CommitMessage, Policy, ProhibitedPattern};

pub(crate) fn policy_list() -> Vec<Policy> {
	vec![
		Policy::AsciiOnly,
		Policy::CommitMessage(CommitMessage {
			ascii: true,
			body: false,
			limit: 80,
			pattern: Some("^[a-z]+: ".to_owned()),
		}),
		Policy::FileSize { limit: 2 },
		Policy::FinalNewline,
		Policy::LargeFile { limit: 8 },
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
		Policy::Syntax,
		Policy::TrailingSpace,
	]
}
