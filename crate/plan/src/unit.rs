use std::path::Path;

use once::Key;
use verdict::Subject;

use crate::PlannedUnit;
use crate::check_scope::CheckScope;
use crate::check_survey::CheckSurvey;
use crate::unit_key::UnitKey;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Unit<'plan> {
	pub key: Key,
	pub place: UnitPlace<'plan>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum UnitPlace<'plan> {
	File(usize, &'plan Path),
	Folder(&'plan Path),
	Message(&'plan Path),
	Project,
}

impl Unit<'_> {
	pub(crate) fn planned(&self) -> PlannedUnit {
		PlannedUnit {
			key: self.key,
			subject: self.subject(),
		}
	}

	pub(crate) fn subject(&self) -> Subject {
		match self.place {
			UnitPlace::File(_, path) | UnitPlace::Message(path) => {
				Subject::File(path.to_path_buf())
			}
			UnitPlace::Folder(path) => Subject::Directory(path.to_path_buf()),
			UnitPlace::Project => Subject::Project,
		}
	}
}

pub(crate) fn key_of(
	survey: &CheckSurvey<'_>,
	unit_key: &UnitKey,
	subject: &Subject,
) -> Option<Key> {
	match subject {
		Subject::Directory(path) => survey
			.unit_folder_list
			.contains(&path.as_path())
			.then(|| unit_key.whole(survey, Some(path))),
		Subject::File(path) => {
			let position = survey.survey.position(path)?;
			survey
				.file(position)
				.filter(|_| survey.position_list.binary_search(&position).is_ok())
				.map(|file| unit_key.file(survey, position, file))
		}
		Subject::Project => Some(unit_key.whole(survey, None)),
	}
}

pub(crate) fn unit_list<'plan>(
	scope: &CheckScope<'plan>,
	is_whole: bool,
	touches_project: impl Fn() -> bool,
) -> Vec<Unit<'plan>> {
	let survey = scope.survey;
	let unit_key = UnitKey::new(&scope.identity.key);
	if survey.is_directory_unit() {
		return survey
			.unit_folder_list
			.iter()
			.filter(|folder| is_whole || scope.touches_folder(folder))
			.map(|folder| Unit {
				key: unit_key.whole(survey, Some(folder)),
				place: UnitPlace::Folder(folder),
			})
			.collect();
	}
	if survey.is_file_unit() {
		return survey
			.position_list
			.iter()
			.filter_map(|position| Some((*position, survey.file(*position)?)))
			.filter(|(_, file)| is_whole || scope.touches_file(file))
			.map(|(position, file)| Unit {
				key: unit_key.file(survey, position, file),
				place: UnitPlace::File(position, file.path),
			})
			.collect();
	}
	(is_whole || touches_project())
		.then(|| Unit {
			key: unit_key.whole(survey, None),
			place: UnitPlace::Project,
		})
		.into_iter()
		.collect()
}
