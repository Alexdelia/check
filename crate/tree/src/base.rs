use crate::revision::parsed;
use crate::{Git, GitError, ObjectId};

const ANY_REVISION_PREFIX: &str = "";
const BRANCH_PREFIX: &str = "refs/heads/";
const CANDIDATE_LIST: [&str; 5] = [
	REMOTE_HEAD,
	"refs/remotes/origin/main",
	"refs/remotes/origin/master",
	"refs/heads/main",
	"refs/heads/master",
];
const CONVENTIONAL_BRANCH_LIST: [&str; 2] = ["main", "master"];
const REMOTE_HEAD: &str = "refs/remotes/origin/HEAD";
const REMOTE_NAME_PREFIX: &str = "origin/";
const REMOTE_PREFIX: &str = "refs/remotes/";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Base {
	pub commit: ObjectId,
	pub name: String,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BaseSource {
	#[default]
	Any,
	Remote,
}

#[derive(Debug)]
struct Reference {
	commit: ObjectId,
	name: String,
	target: String,
}

pub(crate) fn base(
	git: &Git<'_>,
	configured: Option<&str>,
	head: &ObjectId,
	source: BaseSource,
) -> Result<Option<Base>, GitError> {
	let candidate_list = match (configured, source) {
		(Some(name), BaseSource::Any) => vec![configured_base(git, name)?],
		(Some(name), BaseSource::Remote) => remote_base(git, name)?.into_iter().collect(),
		(None, _) => conventional_base_list(git, source)?,
	};
	let Some(expected) = candidate_list.first() else {
		return Ok(None);
	};
	let ancestor = best_common_ancestor(git, head, &candidate_list)?;
	Ok(ancestor.map(|commit| Base {
		commit,
		name: expected.name.clone(),
	}))
}

fn best_common_ancestor(
	git: &Git<'_>,
	head: &ObjectId,
	candidate_list: &[Base],
) -> Result<Option<ObjectId>, GitError> {
	let call = git
		.steady_call(&["merge-base", &head.to_string()])
		.argument_list(candidate_list.iter().map(|base| base.commit.to_string()));
	git.answer(&call)?
		.map(|captured| parsed(&call, &captured.stdout))
		.transpose()
}

fn configured_base(git: &Git<'_>, name: &str) -> Result<Base, GitError> {
	for prefix in [BRANCH_PREFIX, REMOTE_PREFIX, ANY_REVISION_PREFIX] {
		if let Some(commit) = git.commit(&format!("{prefix}{name}"))? {
			return Ok(Base {
				commit,
				name: name.to_owned(),
			});
		}
	}
	Err(GitError::UnknownBase {
		name: name.to_owned(),
	})
}

fn remote_base(git: &Git<'_>, name: &str) -> Result<Option<Base>, GitError> {
	for prefix in [REMOTE_PREFIX, "refs/remotes/origin/"] {
		if let Some(commit) = git.commit(&format!("{prefix}{name}"))? {
			return Ok(Some(Base {
				commit,
				name: short_name(&format!("{prefix}{name}")),
			}));
		}
	}
	Ok(None)
}

fn conventional_base_list(git: &Git<'_>, source: BaseSource) -> Result<Vec<Base>, GitError> {
	let reference_list = reference_list(git, &CANDIDATE_LIST)?;
	Ok(CANDIDATE_LIST
		.iter()
		.filter(|candidate| source == BaseSource::Any || candidate.starts_with(REMOTE_PREFIX))
		.filter_map(|candidate| {
			reference_list
				.iter()
				.find(|reference| reference.name == *candidate)
		})
		.map(|reference| Base {
			commit: reference.commit,
			name: short_name(if reference.target.is_empty() {
				&reference.name
			} else {
				&reference.target
			}),
		})
		.collect())
}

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
		.map(|reference| short_name(&reference.target))
		.filter(|target| !target.is_empty())
		.map_or_else(
			|| CONVENTIONAL_BRANCH_LIST.contains(&branch),
			|target| target.strip_prefix(REMOTE_NAME_PREFIX) == Some(branch),
		))
}

fn reference(line: &str) -> Option<Reference> {
	let mut field_list = line.split(' ');
	Some(Reference {
		commit: ObjectId::parse(field_list.next()?.as_bytes())?,
		name: field_list.next()?.to_owned(),
		target: field_list.next()?.to_owned(),
	})
}

fn reference_list(git: &Git<'_>, name_list: &[&str]) -> Result<Vec<Reference>, GitError> {
	let call = git
		.steady_call(&[
			"for-each-ref",
			"--format=%(objectname) %(refname) %(symref)",
		])
		.argument_list(name_list.iter().copied());
	let captured = git.passed(&call)?;
	String::from_utf8_lossy(&captured.stdout)
		.lines()
		.map(reference)
		.collect::<Option<_>>()
		.ok_or_else(|| GitError::output(&call))
}

fn short_name(reference: &str) -> String {
	reference
		.strip_prefix(REMOTE_PREFIX)
		.or_else(|| reference.strip_prefix(BRANCH_PREFIX))
		.unwrap_or(reference)
		.to_owned()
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
