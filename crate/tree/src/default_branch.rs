use crate::reference::{BRANCH_PREFIX, REMOTE_HEAD, reference_list, short_name};
use crate::{Git, GitError};

const CONVENTIONAL_BRANCH_LIST: [&str; 2] = ["main", "master"];
const REMOTE_NAME_PREFIX: &str = "origin/";

pub(crate) fn is_default_branch(
	git: &Git<'_>,
	configured: Option<&str>,
	branch: &str,
) -> Result<bool, GitError> {
	if let Some(name) = configured
		&& without_remote(git, name)? == branch
	{
		return Ok(true);
	}
	Ok(reference_list(git, &[REMOTE_HEAD])?
		.first()
		.map(|reference| short_name(reference.target()))
		.filter(|target| !target.is_empty())
		.map_or_else(
			|| CONVENTIONAL_BRANCH_LIST.contains(&branch),
			|target| target.strip_prefix(REMOTE_NAME_PREFIX) == Some(branch),
		))
}

fn without_remote(git: &Git<'_>, configured: &str) -> Result<String, GitError> {
	let name = short_name(configured);
	if configured.starts_with(BRANCH_PREFIX) || !name.contains('/') {
		return Ok(name);
	}
	let remote_text = git.passed(&git.steady_call(&["remote"]))?.text();
	Ok(remote_text
		.lines()
		.find_map(|remote| name.strip_prefix(remote)?.strip_prefix('/'))
		.unwrap_or(&name)
		.to_owned())
}
