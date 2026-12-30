use ::policy::{CommitMessage, Policy, ProhibitedPattern, pattern_error};

use crate::preset::option_value::{byte_limit, count, flag, required, text};
use crate::preset::outline::{every_file, files, per_file};
use crate::{Kind, Preset, PresetFile, PresetInput, Stage};

const COMMENTED: PresetFile = files(&[
	"*.bash", "*.nix", "*.py", "*.rs", "*.sh", "*.toml", "*.ts", "*.tsx", "*.yaml", "*.yml",
]);
const LARGE_FILE_LIMIT: u64 = 1 << 20;
const LINE_LIMIT: usize = 300;
const PATTERN: &str = "pattern";
const RUST: PresetFile = files(&["*.rs"]);
const STRUCTURED: PresetFile = files(&["*.json", "*.toml"]);
const SUBJECT_LIMIT: usize = 80;

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		detect: &["ascii-only.bash", "ascii-only.sh"],
		..per_file(
			"ascii-only",
			"only ASCII, Latin letters accepted in Markdown",
			|_| Ok(Kind::Policy(Policy::AsciiOnly)),
		)
	},
	Preset {
		file: files(&[]),
		option: &["ascii", "body", "limit", "pattern"],
		stage: Stage::Message,
		..per_file(
			"commit-message",
			"commit message of 1 short ASCII line, shape by `pattern`",
			commit_message,
		)
	},
	Preset {
		detect: &["file-size.bash", "file-size.sh"],
		option: &["limit"],
		..per_file("file-size", "number of lines of a file", file_size)
	},
	Preset {
		file: PresetFile {
			exclude: &[
				"*.ambr",
				"*.diff",
				"*.golden",
				"*.patch",
				"*.snap",
				"*.snapshot",
			],
			..every_file(true)
		},
		..per_file("final-newline", "a text file ends with 1 newline", |_| {
			Ok(Kind::Policy(Policy::FinalNewline))
		})
	},
	Preset {
		file: every_file(false),
		option: &["limit"],
		..per_file("large-file", "size of a file in bytes", large_file)
	},
	Preset {
		detect: &["**"],
		..per_file("merge-conflict", "no conflict marker left behind", |_| {
			Ok(Kind::Policy(Policy::MergeConflict))
		})
	},
	Preset {
		detect: &["no-comment.bash", "no-comment.sh"],
		file: COMMENTED,
		..per_file("no-comment", "no comment in code", |_| {
			Ok(Kind::Policy(Policy::NoComment))
		})
	},
	Preset {
		detect: &["no-lint-suppression.bash", "no-lint-suppression.sh"],
		file: RUST,
		..per_file(
			"no-lint-suppression",
			"no Rust lint turned off in place",
			|_| Ok(Kind::Policy(Policy::NoLintSuppression)),
		)
	},
	Preset {
		detect: &["no-node.bash", "no-node.sh"],
		file: every_file(false),
		..per_file("no-node", "nothing of the Node ecosystem", |_| {
			Ok(Kind::Policy(Policy::NoNode))
		})
	},
	Preset {
		detect: &["no-unsafe.bash", "no-unsafe.sh"],
		file: RUST,
		..per_file("no-unsafe", "no unsafe Rust", |_| {
			Ok(Kind::Policy(Policy::NoUnsafe))
		})
	},
	Preset {
		option: &["message", "pattern"],
		..per_file("pattern", "no text matching a pattern", pattern)
	},
	Preset {
		detect: &["**"],
		..per_file("private-key", "no private key", |_| {
			Ok(Kind::Policy(Policy::PrivateKey))
		})
	},
	Preset {
		detect: STRUCTURED.include,
		file: STRUCTURED,
		..per_file("syntax", "TOML and JSON files parse", |_| {
			Ok(Kind::Policy(Policy::Syntax))
		})
	},
	Preset {
		file: PresetFile {
			exclude: &[
				"*.ambr",
				"*.csv",
				"*.diff",
				"*.golden",
				"*.patch",
				"*.snap",
				"*.snapshot",
				"*.tsv",
			],
			..every_file(true)
		},
		..per_file("trailing-space", "no space at the end of a line", |_| {
			Ok(Kind::Policy(Policy::TrailingSpace))
		})
	},
];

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

fn pattern(input: &PresetInput<'_>) -> Result<Kind, String> {
	Ok(Kind::Policy(Policy::Pattern(ProhibitedPattern {
		message: text(input, "message")?,
		pattern: required(
			expression(input)?,
			PATTERN,
			"a regular expression in a string",
		)?,
	})))
}
