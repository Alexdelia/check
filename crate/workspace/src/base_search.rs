use std::path::Path;

use capture::both;
use tree::{Base, BaseSource, Git, GitError, ObjectId};

use crate::open_error::OpenErrorKind;
use crate::target_tree::{TargetTree, known_commit, needed};
use crate::{BaseRule, OpenError, OpenRequest, Target};

#[derive(Debug, Default)]
pub(crate) struct BaseSearch {
	pub base: Option<Base>,
	pub is_default_branch: bool,
	pub warning: Option<String>,
}

impl BaseSearch {
	pub(crate) fn run(
		place: Option<&Git<'static>>,
		request: &OpenRequest,
		target: &TargetTree,
		configured: Option<&str>,
		file: &Path,
	) -> Result<Self, OpenError> {
		if matches!(request.target, Target::Message(_)) {
			return Ok(Self::default());
		}
		let git = match (place, &request.base) {
			(None, BaseRule::Configured | BaseRule::Head | BaseRule::Remote) => {
				return Ok(Self::default());
			}
			_ => needed(place)?,
		};
		let (is_default_branch, found) = both(
			|| is_default_branch(git, request, target, configured),
			|| found_base(git, request, target.head.as_ref(), configured, file),
		);
		let base = found?;
		let is_default = is_default_branch?;
		if let Some(revision) = contained_revision(request, target, base.as_ref()) {
			return Ok(Self {
				base: first_parent(git, revision)?,
				is_default_branch: is_default,
				warning: None,
			});
		}
		let search = Self {
			base,
			is_default_branch: is_default,
			warning: None,
		};
		Ok(Self {
			warning: search.warning(&request.base, configured, file),
			..search
		})
	}

	fn warning(&self, rule: &BaseRule, configured: Option<&str>, file: &Path) -> Option<String> {
		if self.base.is_some() || self.is_default_branch {
			return None;
		}
		let asked = match rule {
			BaseRule::Configured => configured,
			BaseRule::Head | BaseRule::Remote => return None,
			BaseRule::Revision(name) => Some(name.as_str()),
		};
		Some(asked.map_or_else(
			|| {
				format!(
					"no base found, everything is checked: base = \"origin/main\" in {file}",
					file = file.display()
				)
			},
			|name| format!("no common commit with base '{name}', everything is checked"),
		))
	}
}

fn contained_revision<'request>(
	request: &'request OpenRequest,
	target: &TargetTree,
	base: Option<&Base>,
) -> Option<&'request str> {
	match (&request.target, &request.base) {
		(Target::Commit(revision), BaseRule::Configured) => base
			.filter(|found| target.head.as_ref() == Some(&found.commit))
			.map(|_| revision.as_str()),
		_ => None,
	}
}

fn first_parent(git: &Git<'static>, revision: &str) -> Result<Option<Base>, GitError> {
	let name = format!("{revision}^");
	Ok(git.commit(&name)?.map(|commit| Base { commit, name }))
}

fn found_base(
	git: &Git<'static>,
	request: &OpenRequest,
	commit: Option<&ObjectId>,
	configured: Option<&str>,
	file: &Path,
) -> Result<Option<Base>, OpenError> {
	let asked = match &request.base {
		BaseRule::Head => {
			return Ok(git.head()?.map(|head| Base {
				commit: head,
				name: "HEAD".to_owned(),
			}));
		}
		BaseRule::Revision(name) => Some((name, known_commit(git, name)?)),
		BaseRule::Configured | BaseRule::Remote => None,
	};
	let Some(start) = commit else {
		return Ok(None);
	};
	if let Some((name, revision)) = asked {
		return Ok(git
			.base(Some(&revision.to_string()), start, BaseSource::Any)?
			.map(|base| Base {
				name: name.clone(),
				..base
			}));
	}
	let source = if request.base == BaseRule::Remote {
		BaseSource::Remote
	} else {
		BaseSource::Any
	};
	git.base(configured, start, source).map_err(|error| {
		if let GitError::UnknownBase { name } = error {
			unknown_base(&name, file)
		} else {
			error.into()
		}
	})
}

fn is_default_branch(
	git: &Git<'static>,
	request: &OpenRequest,
	target: &TargetTree,
	configured: Option<&str>,
) -> Result<bool, GitError> {
	let is_asked = matches!(request.base, BaseRule::Configured | BaseRule::Head);
	target
		.branch
		.as_deref()
		.filter(|_| is_asked)
		.map_or(Ok(false), |branch| {
			git.is_default_branch(configured, branch)
		})
}

fn unknown_base(name: &str, file: &Path) -> OpenError {
	OpenError::new(
		OpenErrorKind::Setting,
		format!("base '{name}' is unknown to git"),
	)
	.with_help(&format!(
		"git fetch, or change base in {file}",
		file = file.display()
	))
}
