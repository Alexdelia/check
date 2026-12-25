use crate::git_env::Config;
use crate::revision::parsed;
use crate::{Git, GitError, ObjectFormat, ObjectId};

const CONFIG_LIST: [Config; 1] = [("i18n.commitEncoding", "UTF-8")];
const DATE: &str = "@1 +0000";
const EMAIL: &str = "check@localhost";
const MESSAGE: &str = "snapshot";
const NAME: &str = "check";
const RECORDED_DATE: &str = "1 +0000";

pub(crate) fn expected_commit(format: ObjectFormat, tree: &ObjectId) -> ObjectId {
	let person = format!("{NAME} <{EMAIL}> {RECORDED_DATE}");
	let content = format!("tree {tree}\nauthor {person}\ncommitter {person}\n\n{MESSAGE}\n");
	ObjectId::of_commit(format, content.as_bytes())
}

pub(crate) fn write_commit(git: &Git<'_>, tree: &ObjectId) -> Result<ObjectId, GitError> {
	let call = git
		.steady_call_with(
			&["commit-tree", "-m", MESSAGE, &format!("{tree}^{{tree}}")],
			&CONFIG_LIST,
		)
		.env("GIT_AUTHOR_DATE", DATE)
		.env("GIT_AUTHOR_EMAIL", EMAIL)
		.env("GIT_AUTHOR_NAME", NAME)
		.env("GIT_COMMITTER_DATE", DATE)
		.env("GIT_COMMITTER_EMAIL", EMAIL)
		.env("GIT_COMMITTER_NAME", NAME);
	let captured = git.passed(&call)?;
	parsed(&call, &captured.stdout)
}
