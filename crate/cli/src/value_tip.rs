use std::ffi::OsString;

use app::{AppId, Environment, Exit};
use ui::{Stdio, color_enabled};

use crate::usage_error::{has_value_tip, usage_error};

const OPTION_START: &[u8] = b"-";

pub(crate) fn value_tip_refusal(app: AppId, argument_list: &[OsString]) -> Option<Exit> {
	let has_option = argument_list
		.iter()
		.any(|word| word.as_encoded_bytes().starts_with(OPTION_START));
	if !has_option {
		return None;
	}
	let error = usage_error(app, argument_list)?;
	let rendered = error.render();
	let plain = rendered.to_string();
	if !has_value_tip(&plain) {
		return None;
	}
	let env = Environment::from_process(app);
	let mut stdio = Stdio::process(&env.ui);
	let text = if color_enabled(None, stdio.terminal().stderr_is_terminal, &env.ui) {
		rendered.ansi().to_string()
	} else {
		plain
	};
	let written = stdio.machine().err(&without_value_tip(&text));
	Some(written.map_or(Exit::IoError, |()| Exit::Usage))
}

pub(crate) fn without_value_tip(text: &str) -> String {
	let kept_list: Vec<&str> = text.lines().filter(|line| !has_value_tip(line)).collect();
	let mut line_list: Vec<&str> = Vec::with_capacity(kept_list.len());
	for line in kept_list {
		let is_repeated = line.is_empty() && line_list.last().is_some_and(|last| last.is_empty());
		if !is_repeated {
			line_list.push(line);
		}
	}
	format!("{text}\n", text = line_list.join("\n"))
}
