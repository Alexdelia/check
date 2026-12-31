use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use setting::FileRule;

use crate::check_survey::CheckSurvey;
use crate::found_config::FoundConfig;
use crate::literal_input::{GLOB_SIGN_LIST, NEGATION, pattern_iter};
use crate::survey::Survey;

const RECURSIVE: &str = "**";

#[derive(Debug, Eq, PartialEq)]
struct PatternPlace {
	below: Option<PathBuf>,
	folder: PathBuf,
}

impl PatternPlace {
	fn holds(&self, folder: &Path) -> bool {
		folder == self.folder
			|| self
				.below
				.as_ref()
				.is_some_and(|above| folder.starts_with(above))
	}

	fn of(pattern: &str) -> Option<Self> {
		if pattern.starts_with(NEGATION) {
			return None;
		}
		let wanted = pattern.strip_suffix('/').unwrap_or(pattern);
		if !wanted.contains('/') {
			return Some(Self {
				below: Some(PathBuf::new()),
				folder: PathBuf::new(),
			});
		}
		let part_list: Vec<&str> = wanted
			.split('/')
			.filter(|part| !part.is_empty() && *part != ".")
			.collect();
		let (last, above) = part_list.split_last()?;
		let known_list: Vec<&str> = above
			.iter()
			.copied()
			.take_while(|part| !part.contains(GLOB_SIGN_LIST))
			.collect();
		let folder: PathBuf = known_list.iter().collect();
		let below = if known_list.len() < above.len() || *last == RECURSIVE {
			Some(folder.clone())
		} else {
			(!last.contains(GLOB_SIGN_LIST)).then(|| folder.join(last))
		};
		Some(Self { below, folder })
	}
}

fn existing_above(survey: &Survey<'_>, folder: &Path) -> Option<PathBuf> {
	folder
		.ancestors()
		.find(|known| survey.folder(known).is_some() || survey.view.place.join(known).is_dir())
		.map(Path::to_path_buf)
}

fn rule_folder_set(survey: &Survey<'_>, rule: &FileRule) -> BTreeSet<PathBuf> {
	let place_list: Vec<PatternPlace> = pattern_iter(rule).filter_map(PatternPlace::of).collect();
	let nearest = place_list
		.iter()
		.filter_map(|place| existing_above(survey, &place.folder));
	survey
		.folder_list
		.iter()
		.filter(|folder| place_list.iter().any(|place| place.holds(folder.path)))
		.map(|folder| folder.path.to_path_buf())
		.chain(nearest)
		.collect()
}

pub(crate) fn watched_folder_set(survey: &CheckSurvey<'_>) -> BTreeSet<PathBuf> {
	let known = survey.survey;
	let config = FoundConfig::new(survey).folder_list();
	let mut folder_set = match &survey.check.input {
		Some(rule) => rule_folder_set(known, rule),
		None if survey.is_file_unit() => BTreeSet::new(),
		None => known
			.folder_list
			.iter()
			.map(|folder| folder.path.to_path_buf())
			.collect(),
	};
	folder_set.extend(config);
	folder_set
}
