use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::Path;

use policy::{MessageCleanup, MessageForm};
use tree::{Git, configured_value};
use workspace::Workspace;

const CANDIDATE_LIST: &[u8] = b"#;@!$%^&|:";
const CHOSEN_BY_GIT: &[u8] = b"auto";
const CLEANUP: &str = "commit.cleanup";
const COMMENT_LIST: [&str; 2] = ["core.commentString", "core.commentChar"];
const EDITOR: &str = "GIT_EDITOR";
const NO_EDITOR: &str = ":";
const SCISSORS: &[u8] = b" ------------------------ >8 ------------------------";

pub(crate) fn message_form(workspace: &Workspace, path: &Path) -> io::Result<MessageForm> {
	let is_edited = workspace.caller.variable(EDITOR) != Some(OsStr::new(NO_EDITOR));
	let Some(git) = &workspace.git else {
		return Ok(MessageForm {
			is_edited,
			..MessageForm::default()
		});
	};
	let setting = configured_value(git, CLEANUP).map_err(io::Error::other)?;
	Ok(MessageForm {
		cleanup: cleanup(setting.as_deref(), is_edited),
		comment: comment(git, path)?,
		is_edited,
	})
}

pub(crate) fn chosen_comment(content: &[u8]) -> Vec<u8> {
	let line_list = || {
		content
			.split(|byte| *byte == b'\n')
			.map(<[u8]>::trim_ascii_end)
			.filter_map(<[u8]>::split_first)
			.filter(|(first, _)| CANDIDATE_LIST.contains(first))
	};
	let last_line = content
		.trim_ascii_end()
		.split(|byte| *byte == b'\n')
		.next_back()
		.and_then(<[u8]>::first)
		.filter(|first| CANDIDATE_LIST.contains(first));
	let found = line_list()
		.find(|(_, rest)| *rest == SCISSORS)
		.map(|(first, _)| first)
		.or(last_line);
	vec![found.copied().unwrap_or(b'#')]
}

const fn cleanup(setting: Option<&[u8]>, is_edited: bool) -> MessageCleanup {
	match setting {
		Some(b"scissors") if is_edited => MessageCleanup::Scissors,
		Some(b"strip") => MessageCleanup::Comment,
		Some(b"verbatim") => MessageCleanup::Nothing,
		Some(b"scissors" | b"whitespace") => MessageCleanup::Space,
		_ if is_edited => MessageCleanup::Comment,
		_ => MessageCleanup::Space,
	}
}

fn comment(git: &Git<'_>, path: &Path) -> io::Result<Vec<u8>> {
	for name in COMMENT_LIST {
		match configured_value(git, name).map_err(io::Error::other)? {
			Some(value) if value.eq_ignore_ascii_case(CHOSEN_BY_GIT) => {
				return Ok(chosen_comment(&fs::read(path).unwrap_or_default()));
			}
			Some(value) if !value.is_empty() => return Ok(value),
			Some(_) | None => {}
		}
	}
	Ok(MessageForm::default().comment)
}
