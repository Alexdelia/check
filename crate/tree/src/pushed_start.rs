use std::ffi::{OsStr, OsString};

use crate::{Git, GitError};

pub fn pushed_start(
	git: &Git<'_>,
	remote: &OsStr,
	local_id: &str,
	remote_id: Option<&str>,
) -> Result<Option<String>, GitError> {
	if let Some(known) = remote_id
		&& git.commit(known)?.is_some()
	{
		return Ok(Some(known.to_owned()));
	}
	let mut of_remote = OsString::from("--remotes=");
	of_remote.push(remote);
	let call = git
		.steady_call(&["rev-list", "--topo-order", "--reverse", local_id, "--not"])
		.argument_list([of_remote]);
	let new_list = git.passed(&call)?.text();
	let Some(first) = new_list.lines().next() else {
		return Ok(Some(local_id.to_owned()));
	};
	Ok(git
		.commit(&format!("{first}^"))?
		.map(|parent| parent.to_string()))
}
