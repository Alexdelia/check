use ::policy::{
	CommitMessage, Convention, LineEnding, Policy, ProhibitedPattern, convention_error,
	pattern_error,
};

use crate::preset::Plain;
use crate::preset::option_value::{byte_limit, choice, count, flag, required, text, text_list};
use crate::{Kind, PresetInput};

const LARGE_FILE_LIMIT: u64 = 1 << 20;
const LINE_LIMIT: usize = 300;
const CONVENTION: &str = "convention";
const CONVENTION_LIST: [&str; 1] = ["conventional"];
const ENDING_LIST: [&str; 2] = ["crlf", "lf"];
const PATTERN: &str = "pattern";
const SUBJECT_LIMIT: usize = 100;

pub(super) fn policy(name: &str) -> Option<Plain> {
	Some(match name {
		"ascii-only" => |_| Ok(Kind::Policy(Policy::AsciiOnly)),
		"byte-order-mark" => |_| Ok(Kind::Policy(Policy::ByteOrderMark)),
		"commit-message" => commit_message,
		"executable" => executable,
		"file-name" => |_| Ok(Kind::Policy(Policy::FileName)),
		"file-size" => file_size,
		"final-newline" => |_| Ok(Kind::Policy(Policy::FinalNewline)),
		"large-file" => large_file,
		"line-ending" => line_ending,
		"link" => |_| Ok(Kind::Policy(Policy::Link)),
		"merge-conflict" => |_| Ok(Kind::Policy(Policy::MergeConflict)),
		"no-comment" => |_| Ok(Kind::Policy(Policy::NoComment)),
		"no-lint-suppression" => |_| Ok(Kind::Policy(Policy::NoLintSuppression)),
		"no-node" => |_| Ok(Kind::Policy(Policy::NoNode)),
		"no-unsafe" => |_| Ok(Kind::Policy(Policy::NoUnsafe)),
		"pattern" => prohibited,
		"private-key" => |_| Ok(Kind::Policy(Policy::PrivateKey)),
		"sorted" => |_| Ok(Kind::Policy(Policy::Sorted)),
		"syntax" => |_| Ok(Kind::Policy(Policy::Syntax)),
		"trailing-space" => |_| Ok(Kind::Policy(Policy::TrailingSpace)),
		_ => return None,
	})
}

pub(super) fn repairs(name: &str) -> bool {
	matches!(
		name,
		"byte-order-mark" | "final-newline" | "line-ending" | "sorted" | "trailing-space"
	)
}

fn commit_message(input: &PresetInput<'_>) -> Result<Kind, String> {
	Ok(Kind::Policy(Policy::CommitMessage(CommitMessage {
		ascii: flag(input, "ascii")?.unwrap_or(false),
		body: flag(input, "body")?.unwrap_or(true),
		convention: convention(input)?,
		limit: count(input, "limit")?.unwrap_or(SUBJECT_LIMIT),
		pattern: expression(input)?,
	})))
}

fn convention(input: &PresetInput<'_>) -> Result<Option<Convention>, String> {
	let type_list = text_list(input, "type")?;
	let scope_list = text_list(input, "scope")?;
	if choice(input, CONVENTION, &CONVENTION_LIST)?.is_some() {
		let convention = Convention {
			scope_list: scope_list.unwrap_or_default(),
			type_list: type_list.unwrap_or_default(),
		};
		return convention_error(&convention).map_or_else(|| Ok(Some(convention)), Err);
	}
	let alone = type_list
		.map(|_| "type")
		.or_else(|| scope_list.map(|_| "scope"));
	alone.map_or(Ok(None), |name| {
		Err(format!(
			"key '{name}' needs {CONVENTION} = \"conventional\""
		))
	})
}

fn executable(input: &PresetInput<'_>) -> Result<Kind, String> {
	Ok(Kind::Policy(Policy::Executable {
		shebang: flag(input, "shebang")?.unwrap_or(false),
	}))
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

fn line_ending(input: &PresetInput<'_>) -> Result<Kind, String> {
	let wanted = choice(input, "ending", &ENDING_LIST)?;
	Ok(Kind::Policy(Policy::LineEnding {
		ending: wanted.map(|name| match name.as_str() {
			"crlf" => LineEnding::CarriageReturnNewline,
			_ => LineEnding::Newline,
		}),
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
