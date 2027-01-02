use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::Path;

use policy::{MessageCleanup, MessageForm};
use tree::{ConfiguredValue, configured_value_list};
use workspace::Workspace;

const CANDIDATE_LIST: &[u8] = b"#;@!$%^&|:";
const CHOSEN_BY_GIT: &[u8] = b"auto";
const CLEANUP: &str = "commit.cleanup";
const EDITOR: &str = "GIT_EDITOR";
const GIVEN_COUNT: &str = "GIT_CONFIG_COUNT";
const GIVEN_KEY: &[u8] = b"GIT_CONFIG_KEY_";
const GIVEN_LIST: &str = "GIT_CONFIG_PARAMETERS";
const GIVEN_VALUE: &[u8] = b"GIT_CONFIG_VALUE_";
const NO_EDITOR: &str = ":";
const SCISSORS: &[u8] = b" ------------------------ >8 ------------------------";
const SETTING: &str = r"^(commit\.cleanup|core\.comment(char|string))$";

pub(crate) fn message_form(workspace: &Workspace, path: &Path) -> io::Result<MessageForm> {
	let content = fs::read(path).unwrap_or_default();
	let setting_list = workspace.git.as_ref().map_or_else(
		|| Ok(Vec::new()),
		|git| {
			configured_value_list(git, SETTING, &given_setting_list(workspace))
				.map_err(io::Error::other)
		},
	)?;
	let (cleanup_list, comment_list): (Vec<_>, Vec<_>) = setting_list
		.into_iter()
		.partition(|(name, _)| name == CLEANUP);
	let comment = comment(&comment_list, &content);
	let is_edited = workspace.caller.variable(EDITOR) != Some(OsStr::new(NO_EDITOR))
		|| holds_status(&content, &comment);
	Ok(MessageForm {
		cleanup: cleanup(
			cleanup_list.last().map(|(_, value)| value.as_slice()),
			is_edited,
		),
		comment,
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

pub(crate) fn comment(setting_list: &[ConfiguredValue], content: &[u8]) -> Vec<u8> {
	match setting_list.last() {
		Some((_, value)) if value.eq_ignore_ascii_case(CHOSEN_BY_GIT) => chosen_comment(content),
		Some((_, value)) if !value.is_empty() => value.clone(),
		Some(_) | None => MessageForm::default().comment,
	}
}

fn given_setting_list(workspace: &Workspace) -> Vec<(OsString, OsString)> {
	workspace
		.caller
		.variable_map
		.iter()
		.filter(|(name, _)| {
			let text = name.as_encoded_bytes();
			*name == GIVEN_COUNT
				|| *name == GIVEN_LIST
				|| text.starts_with(GIVEN_KEY)
				|| text.starts_with(GIVEN_VALUE)
		})
		.map(|(name, value)| (name.clone(), value.clone()))
		.collect()
}

pub(crate) fn holds_status(content: &[u8], comment: &[u8]) -> bool {
	let mut block = content
		.trim_ascii_end()
		.rsplit(|byte| *byte == b'\n')
		.take_while(|line| line.starts_with(comment));
	block.next().is_some() && block.any(|line| line == comment)
}
