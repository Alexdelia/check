use crate::reference::{
	BRANCH_PREFIX, REMOTE_HEAD, REMOTE_PREFIX, Reference, reference_list, short_name,
};
use crate::revision::parsed;
use crate::{Git, GitError, ObjectId};

const ANY_REVISION_PREFIX: &str = "";
const LOCAL_CANDIDATE_LIST: [&str; 2] = ["refs/heads/main", "refs/heads/master"];
const REMOTE_CANDIDATE_LIST: [&str; 3] = [
	REMOTE_HEAD,
	"refs/remotes/origin/main",
	"refs/remotes/origin/master",
];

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

pub(crate) fn base(
	git: &Git<'_>,
	configured: Option<&str>,
	head: &ObjectId,
	source: BaseSource,
) -> Result<Option<Base>, GitError> {
	let candidate_list = match (configured, source) {
		(Some(name), BaseSource::Any) => vec![configured_base(git, name)?],
		(Some(name), BaseSource::Remote) => remote_base(git, name)?.into_iter().collect(),
		(None, BaseSource::Any) => return conventional_base(git, head),
		(None, BaseSource::Remote) => base_list(&existing_list(git, &REMOTE_CANDIDATE_LIST)?),
	};
	common_base(git, head, &candidate_list)
}

fn base_list(reference_list: &[Reference]) -> Vec<Base> {
	reference_list.iter().map(Reference::as_base).collect()
}

fn common_base(
	git: &Git<'_>,
	head: &ObjectId,
	candidate_list: &[Base],
) -> Result<Option<Base>, GitError> {
	let Some(expected) = candidate_list.first() else {
		return Ok(None);
	};
	if candidate_list.iter().any(|base| base.commit == *head) {
		return Ok(Some(Base {
			commit: *head,
			name: expected.name.clone(),
		}));
	}
	let call = git
		.steady_call(&["merge-base", &head.to_string()])
		.argument_list(candidate_list.iter().map(|base| base.commit.to_string()));
	let Some(captured) = git.answer(&call)? else {
		return Ok(None);
	};
	Ok(Some(Base {
		commit: parsed(&call, &captured.stdout)?,
		name: expected.name.clone(),
	}))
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

fn contains(git: &Git<'_>, commit: &ObjectId, head: &ObjectId) -> Result<bool, GitError> {
	if commit == head {
		return Ok(true);
	}
	git.answer(&git.steady_call(&[
		"merge-base",
		"--is-ancestor",
		&head.to_string(),
		&commit.to_string(),
	]))
	.map(|answer| answer.is_some())
}

fn conventional_base(git: &Git<'_>, head: &ObjectId) -> Result<Option<Base>, GitError> {
	let mut candidate_list = existing_list(
		git,
		&[
			REMOTE_CANDIDATE_LIST.as_slice(),
			LOCAL_CANDIDATE_LIST.as_slice(),
		]
		.concat(),
	)?;
	let nearest = common_base(git, head, &base_list(&candidate_list))?;
	if nearest.as_ref().is_none_or(|base| base.commit != *head) {
		return Ok(nearest);
	}
	let mut merged_list = Vec::new();
	for candidate in &candidate_list {
		if candidate.name().starts_with(BRANCH_PREFIX) && contains(git, candidate.commit(), head)? {
			merged_list.push(candidate.name().to_owned());
		}
	}
	candidate_list.retain(|candidate| !merged_list.iter().any(|name| name == candidate.name()));
	Ok(common_base(git, head, &base_list(&candidate_list))?.or(nearest))
}

fn existing_list(git: &Git<'_>, name_list: &[&str]) -> Result<Vec<Reference>, GitError> {
	let found_list = reference_list(git, name_list)?;
	Ok(name_list
		.iter()
		.filter_map(|name| found_list.iter().find(|found| found.name() == *name))
		.cloned()
		.collect())
}

fn remote_base(git: &Git<'_>, configured: &str) -> Result<Option<Base>, GitError> {
	let name = short_name(configured);
	let itself = format!("{REMOTE_PREFIX}{name}");
	let of_any_remote = format!("{REMOTE_PREFIX}*/{name}");
	let found_list = reference_list(git, &[&itself, &of_any_remote])?;
	let of_origin = format!("{REMOTE_PREFIX}origin/{name}");
	let head_of_remote = format!("{itself}/HEAD");
	let same_name_suffix = format!("/{name}");
	Ok([itself, head_of_remote, of_origin]
		.iter()
		.find_map(|place| found_list.iter().find(|found| found.name() == place))
		.or_else(|| {
			found_list
				.iter()
				.find(|found| found.name().ends_with(&same_name_suffix))
		})
		.map(Reference::as_base))
}
