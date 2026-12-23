use capture::Call;

use crate::{Git, GitError, ObjectId};

const BRANCH_PREFIX: &str = "refs/heads/";

pub(crate) fn branch(git: &Git<'_>) -> Result<Option<String>, GitError> {
	git.answer(&git.steady_call(&["symbolic-ref", "--quiet", "HEAD"]))
		.map(|answer| {
			answer.map(|captured| {
				let name = captured.text();
				name.strip_prefix(BRANCH_PREFIX).unwrap_or(&name).to_owned()
			})
		})
}

pub(crate) fn commit(git: &Git<'_>, revision: &str) -> Result<Option<ObjectId>, GitError> {
	let call = git.steady_call(&[
		"rev-parse",
		"--verify",
		"--quiet",
		"--end-of-options",
		&format!("{revision}^{{commit}}"),
	]);
	git.answer(&call)?
		.map(|captured| parsed(&call, &captured.stdout))
		.transpose()
}

pub(crate) fn parsed(call: &Call, output: &[u8]) -> Result<ObjectId, GitError> {
	ObjectId::parse(output.trim_ascii()).ok_or_else(|| GitError::output(call))
}

pub(crate) fn tree_id(git: &Git<'_>, commit: &ObjectId) -> Result<ObjectId, GitError> {
	let call = git.steady_call(&["rev-parse", "--verify", &format!("{commit}^{{tree}}")]);
	let captured = git.passed(&call)?;
	parsed(&call, &captured.stdout)
}
