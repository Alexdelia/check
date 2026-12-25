use crate::{Base, Git, GitError, ObjectId};

pub(crate) const BRANCH_PREFIX: &str = "refs/heads/";
pub(crate) const REMOTE_HEAD: &str = "refs/remotes/origin/HEAD";
pub(crate) const REMOTE_PREFIX: &str = "refs/remotes/";

#[derive(Clone, Debug)]
pub(crate) struct Reference {
	commit: ObjectId,
	name: String,
	target: String,
}

impl Reference {
	pub(crate) fn as_base(&self) -> Base {
		Base {
			commit: self.commit,
			name: short_name(if self.target.is_empty() {
				&self.name
			} else {
				&self.target
			}),
		}
	}

	pub(crate) const fn commit(&self) -> &ObjectId {
		&self.commit
	}

	pub(crate) fn name(&self) -> &str {
		&self.name
	}

	pub(crate) fn target(&self) -> &str {
		&self.target
	}
}

pub(crate) fn history_id(git: &Git<'_>) -> Result<ObjectId, GitError> {
	let call = git.steady_call(&[
		"for-each-ref",
		"--format=%(HEAD) %(objectname) %(refname) %(symref)",
	]);
	let captured = git.passed(&call)?;
	let head = git.head()?.map_or_default(|id| id.to_string());
	Ok(ObjectId::of_blob(
		git.format(),
		&[head.as_bytes(), b"\n", &captured.stdout].concat(),
	))
}

fn parsed_line(line: &str) -> Option<Reference> {
	let mut field_list = line.split(' ');
	Some(Reference {
		commit: ObjectId::parse(field_list.next()?.as_bytes())?,
		name: field_list.next()?.to_owned(),
		target: field_list.next()?.to_owned(),
	})
}

pub(crate) fn reference_list(
	git: &Git<'_>,
	pattern_list: &[&str],
) -> Result<Vec<Reference>, GitError> {
	let call = git
		.steady_call(&[
			"for-each-ref",
			"--format=%(objectname) %(refname) %(symref)",
		])
		.argument_list(pattern_list.iter().copied());
	let captured = git.passed(&call)?;
	String::from_utf8_lossy(&captured.stdout)
		.lines()
		.map(parsed_line)
		.collect::<Option<_>>()
		.ok_or_else(|| GitError::output(&call))
}

pub(crate) fn short_name(reference: &str) -> String {
	reference
		.strip_prefix(REMOTE_PREFIX)
		.or_else(|| reference.strip_prefix(BRANCH_PREFIX))
		.unwrap_or(reference)
		.to_owned()
}
