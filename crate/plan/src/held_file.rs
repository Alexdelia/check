use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use policy::Policy;
use setting::{Check, Kind};
use tree::{ByteRule, Git, GitError};
use workspace::View;

use crate::check_survey::CheckSurvey;

type KnownMap = HashMap<PathBuf, Option<ByteRule>>;

#[derive(Debug, Default)]
pub(crate) struct HeldFile {
	known_map: Mutex<KnownMap>,
}

impl HeldFile {
	pub(crate) fn rule_map(
		&self,
		survey: &CheckSurvey<'_>,
		path_list: Vec<PathBuf>,
	) -> io::Result<BTreeMap<PathBuf, ByteRule>> {
		let view = &survey.survey.view;
		let Some(git) = view.git.filter(|_| matters(survey.check)) else {
			return Ok(BTreeMap::new());
		};
		let mut known_map = self
			.known_map
			.lock()
			.unwrap_or_else(PoisonError::into_inner);
		learn(git, view, &path_list, &mut known_map).map_err(io::Error::other)?;
		Ok(path_list
			.into_iter()
			.filter_map(|path| {
				let rule = known_map.get(&path).copied().flatten()?;
				Some((path, rule))
			})
			.collect())
	}
}

fn learn(
	git: &Git<'_>,
	view: &View<'_>,
	path_list: &[PathBuf],
	known_map: &mut KnownMap,
) -> Result<(), GitError> {
	let unknown_list: Vec<&Path> = path_list
		.iter()
		.map(PathBuf::as_path)
		.filter(|path| !known_map.contains_key(*path))
		.collect();
	let tree = (!view.is_disk).then_some(&view.listing.tree);
	let rule_map = git.byte_rule_map(tree, &unknown_list)?;
	for path in unknown_list {
		let _: Option<Option<ByteRule>> =
			known_map.insert(path.to_path_buf(), rule_map.get(path).copied());
	}
	Ok(())
}

const fn matters(check: &Check) -> bool {
	match &check.kind {
		Kind::Command(command) => command.fix.is_some(),
		Kind::Format(_) => true,
		Kind::Policy(policy) => !matches!(policy, Policy::CommitMessage(_)),
		Kind::Test(_) => false,
	}
}
