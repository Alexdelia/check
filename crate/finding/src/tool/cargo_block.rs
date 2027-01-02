use std::iter;
use std::path::PathBuf;
use std::sync::LazyLock;

use crate::byte_text;
use crate::diagnostic_block::{Block, is_snippet};
use crate::matcher::{Matcher, group, number};
use crate::{Finding, Severity};

const CAUSE: &str = "Caused by:";
const FAILED_PROCESS: &str = "process didn't exit successfully";
const SCRIPT_LINE_LIMIT: usize = 6;
const SCRIPT_STDERR: &str = "--- stderr";

static BARE_FAILURE: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new("^could not (?:compile|document|finalize) `[^`]+`[^`]*$"));
static ADVICE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^note: offline mode \(via|^help: if this error is too confusing",
		r"|^For more information, try '--help'",
	))
});
static FILE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"[`'](?P<quoted>/[^`']*\.(?:lock|rs|toml))[`']",
		r"|(?:^|\s)(?P<path>/\S*\.(?:lock|rs|toml))\b",
	))
});
static MANIFEST: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new("^manifest path `(?P<path>[^`]+)`"));
static MANIFEST_PREFIX: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^(?P<path>\S+\.toml): (?P<message>.+)$"));
static PACKAGE: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r" v[0-9][^ ]* \((?P<path>/[^)`]+)\)"));
static PANIC: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(" panicked at (?P<path>[^:]+):(?P<line>[0-9]+):(?P<column>[0-9]+):?$")
});
static PLAIN_STATUS: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r"^process didn't exit successfully: `.*` \(exit (?:code|status): [^)]*\)$")
});
static POSITION: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(" at line (?P<line>[0-9]+), column (?P<column>[0-9]+)$"));
static PROCESS: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r"(?s)(?P<start>process didn't exit successfully): `.*` (?P<status>\([^`]*\))")
});
static SUMMARY: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^could not (?:compile|document|finalize) .+ due to [0-9]+ previous errors?",
		r"|^build failed, waiting for other jobs to finish",
		r"|^build script logged errors$",
		r"|generated [0-9]+ (?:error|warning)s?\b",
		r"|^aborting due to ",
		r"|^[0-9]+ warnings? emitted",
		r"|^spurious network error",
		r"|^the following packages contain code that will be rejected by a future version of Rust",
	))
});

pub(crate) fn finding(block: &Block<'_>) -> Finding {
	let found = block.finding();
	if block.is_located() {
		return found;
	}
	let base = Finding {
		is_machine: found.severity == Severity::Error,
		..found
	};
	if let Some(captures) = MANIFEST_PREFIX.capture(block.message) {
		return Finding {
			message: group(&captures, "message").unwrap_or_default().to_owned(),
			path: group(&captures, "path").map(byte_text::path),
			..base
		};
	}
	if let Some(line_list) = script_error(block) {
		return script_failure(block, &line_list, base);
	}
	let position = block.body.iter().find_map(|line| POSITION.capture(line));
	Finding {
		column: position
			.as_ref()
			.and_then(|captures| number(captures, "column")),
		detail: Some(context(block)),
		line: position
			.as_ref()
			.and_then(|captures| number(captures, "line")),
		message: with_cause(block),
		path: mentioned_path(block),
		..base
	}
}

pub(crate) fn is_reported_elsewhere(block: &Block<'_>, has_error: bool) -> bool {
	SUMMARY.capture(block.message).is_some() || (has_error && tells_only_a_status(block))
}

fn context(block: &Block<'_>) -> String {
	block
		.body
		.iter()
		.take_while(|line| **line != CAUSE)
		.filter(|line| ADVICE.capture(line).is_none())
		.copied()
		.collect::<Vec<_>>()
		.join("\n")
}

fn mentioned_path(block: &Block<'_>) -> Option<PathBuf> {
	let line_list = || {
		iter::once(block.message)
			.chain(block.body.iter().copied())
			.filter(|line| !line.contains(FAILED_PROCESS))
	};
	let mentioned = |matcher: &Matcher| {
		line_list().find_map(|line| {
			let captures = matcher.capture(line)?;
			group(&captures, "path")
				.or_else(|| group(&captures, "quoted"))
				.map(byte_text::path)
		})
	};
	mentioned(&MANIFEST)
		.or_else(|| mentioned(&FILE))
		.or_else(|| mentioned(&PACKAGE).map(|directory| directory.join("Cargo.toml")))
}

fn script_error<'text>(block: &Block<'text>) -> Option<Vec<&'text str>> {
	if !block
		.message
		.starts_with("failed to run custom build command")
	{
		return None;
	}
	Some(
		block
			.body
			.iter()
			.skip_while(|line| line.trim() != SCRIPT_STDERR)
			.skip(1)
			.map(|line| line.strip_prefix("  ").unwrap_or(line))
			.filter(|line| !line.trim().is_empty())
			.filter(|line| !line.starts_with("note: run with `RUST_BACKTRACE"))
			.collect(),
	)
}

fn script_failure(block: &Block<'_>, line_list: &[&str], base: Finding) -> Finding {
	let last = line_list
		.iter()
		.skip(line_list.len().saturating_sub(SCRIPT_LINE_LIMIT))
		.filter(|line| PANIC.capture(line).is_none())
		.copied()
		.collect::<Vec<_>>()
		.join("\n");
	let panic = line_list.iter().find_map(|line| PANIC.capture(line));
	match panic {
		Some(captures) => Finding {
			column: number(&captures, "column"),
			detail: Some(last),
			line: number(&captures, "line"),
			path: group(&captures, "path").map(byte_text::path),
			..base
		},
		None => Finding {
			detail: Some(last),
			path: mentioned_path(block),
			..base
		},
	}
}

fn tells_only_a_status(block: &Block<'_>) -> bool {
	let is_status = |text: &str| PLAIN_STATUS.capture(text).is_some();
	let has_other_cause = block
		.body
		.iter()
		.skip_while(|line| **line != CAUSE)
		.filter(|line| **line != CAUSE && !line.trim().is_empty())
		.any(|line| !is_status(line.trim()));
	!has_other_cause && (BARE_FAILURE.capture(block.message).is_some() || is_status(block.message))
}

fn with_cause(block: &Block<'_>) -> String {
	let mut part_list = vec![block.message.trim_end_matches(':').to_owned()];
	for paragraph in block.body.split(|line| *line == CAUSE).skip(1) {
		let cause = paragraph
			.iter()
			.filter(|line| !is_snippet(line))
			.map(|line| line.trim())
			.filter(|line| !line.is_empty())
			.collect::<Vec<_>>()
			.join(": ");
		if !cause.is_empty() {
			part_list.push(PROCESS.replace(&cause, "$start $status"));
		}
	}
	part_list.join(": ")
}
