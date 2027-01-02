use std::ffi::OsString;

use crate::{Git, GitError};

pub type ConfiguredValue = (String, Vec<u8>);

pub fn configured_flag(git: &Git<'_>, name: &str) -> Result<Option<bool>, GitError> {
	let call = git.plain_call(&["config", "--type=bool", "--get", name]);
	Ok(git
		.answer(&call)?
		.map(|captured| captured.text().trim() == "true"))
}

pub fn configured_value_list(
	git: &Git<'_>,
	pattern: &str,
	given_list: &[(OsString, OsString)],
) -> Result<Vec<ConfiguredValue>, GitError> {
	let call = given_list.iter().fold(
		git.plain_call(&["config", "--null", "--get-regexp", pattern]),
		|call, (name, value)| call.env(name, value),
	);
	Ok(git.answer(&call)?.map_or_default(|captured| {
		captured
			.stdout
			.split(|byte| *byte == 0)
			.filter(|record| !record.is_empty())
			.map(named_value)
			.collect()
	}))
}

fn named_value(record: &[u8]) -> ConfiguredValue {
	let end = record
		.iter()
		.position(|byte| *byte == b'\n')
		.unwrap_or(record.len());
	let (name, value) = record.split_at_checked(end).unwrap_or((record, &[]));
	(
		String::from_utf8_lossy(name).into_owned(),
		value.strip_prefix(b"\n").unwrap_or(value).to_vec(),
	)
}
