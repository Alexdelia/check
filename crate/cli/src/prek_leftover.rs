use std::collections::BTreeSet;
use std::path::Path;

use app::Exit;
use capture::{Call, Capture};

use crate::failure::Failure;

const HOOK_SECTION: &str = "hook.";
const PREK: &str = "prek";
const UNSET: i32 = 1;

pub(crate) fn prek_leftover_list(
	capture: &dyn Capture,
	directory: &Path,
) -> Result<Vec<String>, Failure> {
	let call = Call::new("git", directory).argument_list([
		"config",
		"--null",
		"--get-regexp",
		r"^hook\..*\.(command|event)$",
	]);
	let captured = capture
		.run(&call)
		.map_err(|error| Failure::new(Exit::OsError, format!("cannot run git: {error}")))?;
	match captured.code {
		Some(0) => Ok(hook_name_list(&String::from_utf8_lossy(&captured.stdout))),
		Some(UNSET) => Ok(Vec::new()),
		_ => Err(Failure::new(
			Exit::OsError,
			format!("git config failed: {text}", text = captured.error_text()),
		)),
	}
}

fn hook_name_list(text: &str) -> Vec<String> {
	let name_set: BTreeSet<&str> = text
		.split('\0')
		.filter_map(|entry| entry.split_once('\n'))
		.filter(|(key, setting)| key.contains(PREK) || setting.contains(PREK))
		.filter_map(|(key, _)| key.strip_prefix(HOOK_SECTION)?.rsplit_once('.'))
		.map(|(name, _)| name)
		.collect();
	name_set.into_iter().map(str::to_owned).collect()
}
