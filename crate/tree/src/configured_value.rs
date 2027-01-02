use crate::{Git, GitError};

pub fn configured_value(git: &Git<'_>, name: &str) -> Result<Option<Vec<u8>>, GitError> {
	let call = git.plain_call(&["config", "--null", "--get", name]);
	Ok(git.answer(&call)?.map(|captured| {
		captured
			.stdout
			.strip_suffix(b"\0")
			.unwrap_or(&captured.stdout)
			.to_vec()
	}))
}
