use ::policy::{CommitMessage, Policy, ProhibitedPattern, pattern_error};

use crate::preset::Plain;
use crate::preset::option_value::{byte_limit, count, flag, required, text};
use crate::{Kind, PresetInput};

const LARGE_FILE_LIMIT: u64 = 1 << 20;
const LINE_LIMIT: usize = 300;
const PATTERN: &str = "pattern";
const SUBJECT_LIMIT: usize = 80;

pub(super) fn policy(name: &str) -> Option<Plain> {
	Some(match name {
		"ascii-only" => |_| Ok(Kind::Policy(Policy::AsciiOnly)),
		"commit-message" => commit_message,
		"file-size" => file_size,
		"final-newline" => |_| Ok(Kind::Policy(Policy::FinalNewline)),
		"large-file" => large_file,
		"merge-conflict" => |_| Ok(Kind::Policy(Policy::MergeConflict)),
		"no-comment" => |_| Ok(Kind::Policy(Policy::NoComment)),
		"no-lint-suppression" => |_| Ok(Kind::Policy(Policy::NoLintSuppression)),
		"no-node" => |_| Ok(Kind::Policy(Policy::NoNode)),
		"no-unsafe" => |_| Ok(Kind::Policy(Policy::NoUnsafe)),
		"pattern" => prohibited,
		"private-key" => |_| Ok(Kind::Policy(Policy::PrivateKey)),
		"syntax" => |_| Ok(Kind::Policy(Policy::Syntax)),
		"trailing-space" => |_| Ok(Kind::Policy(Policy::TrailingSpace)),
		_ => return None,
	})
}

fn commit_message(input: &PresetInput<'_>) -> Result<Kind, String> {
	Ok(Kind::Policy(Policy::CommitMessage(CommitMessage {
		ascii: flag(input, "ascii")?.unwrap_or(true),
		body: flag(input, "body")?.unwrap_or(false),
		limit: count(input, "limit")?.unwrap_or(SUBJECT_LIMIT),
		pattern: expression(input)?,
	})))
}

fn expression(input: &PresetInput<'_>) -> Result<Option<String>, String> {
	let given = text(input, PATTERN)?;
	given
		.as_deref()
		.and_then(pattern_error)
		.map_or(Ok(given), |cause| Err(format!("key '{PATTERN}': {cause}")))
}

fn file_size(input: &PresetInput<'_>) -> Result<Kind, String> {
	Ok(Kind::Policy(Policy::FileSize {
		limit: count(input, "limit")?.unwrap_or(LINE_LIMIT),
	}))
}

fn large_file(input: &PresetInput<'_>) -> Result<Kind, String> {
	Ok(Kind::Policy(Policy::LargeFile {
		limit: byte_limit(input, "limit")?.unwrap_or(LARGE_FILE_LIMIT),
	}))
}

fn prohibited(input: &PresetInput<'_>) -> Result<Kind, String> {
	Ok(Kind::Policy(Policy::Pattern(ProhibitedPattern {
		message: text(input, "message")?,
		pattern: required(
			expression(input)?,
			PATTERN,
			"a regular expression in a string",
		)?,
	})))
}
