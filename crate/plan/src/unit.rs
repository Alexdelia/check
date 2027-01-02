use std::io;
use std::path::Path;

use once::Key;
use policy::FileState;
use verdict::Subject;

use crate::PlannedUnit;
use crate::basis::Basis;
use crate::check_scope::CheckScope;
use crate::check_survey::CheckSurvey;
use crate::file_state::file_state_list;
use crate::survey::SurveyedFile;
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

pub(crate) fn unit_list<'plan>(
	scope: &CheckScope<'plan>,
	is_whole: bool,
	touches_project: impl Fn() -> bool,
) -> io::Result<Vec<Unit<'plan>>> {
	let survey = scope.survey;
	let unit_key = UnitKey::new(&scope.identity.key);
	if is_whole {
		return whole_unit_list(survey, scope.basis, &unit_key);
	}
	if survey.is_directory_unit() {
		return Ok(folder_unit_list(survey, &unit_key, |folder| {
			scope.touches_folder(folder)
		}));
	}
	if survey.is_file_unit() {
		return file_unit_list(survey, scope.basis, &unit_key, |position, file| {
			scope.touches_file(position, file)
		});
	}
	Ok(Vec::from_iter(
		touches_project().then(|| project_unit(survey, &unit_key)),
	))
}

pub(crate) fn unit_of<'plan>(
	survey: &CheckSurvey<'plan>,
	unit_key: &UnitKey,
	subject: &Subject,
	state: &FileState,
) -> Option<Unit<'plan>> {
	match subject {
		Subject::Directory(path) => survey
			.unit_folder_list
			.iter()
			.find(|folder| **folder == path)
			.map(|folder| Unit {
				key: unit_key.whole(survey, Some(folder)),
				place: UnitPlace::Folder(folder),
			}),
		Subject::File(path) => {
			let position = survey.survey.position(path)?;
			survey
				.file(position)
				.filter(|_| survey.position_list.binary_search(&position).is_ok())
				.map(|file| Unit {
					key: unit_key.file(survey, position, file, state),
					place: UnitPlace::File(position, file.path),
				})
		}
		Subject::Project => Some(project_unit(survey, unit_key)),
	}
}

pub(crate) fn whole_unit_list<'plan>(
	survey: &CheckSurvey<'plan>,
	basis: &Basis,
	unit_key: &UnitKey,
) -> io::Result<Vec<Unit<'plan>>> {
	if survey.is_directory_unit() {
		return Ok(folder_unit_list(survey, unit_key, |_| true));
	}
	if survey.is_file_unit() {
		return file_unit_list(survey, basis, unit_key, |_, _| true);
	}
	Ok(vec![project_unit(survey, unit_key)])
}

fn file_unit_list<'plan>(
	survey: &CheckSurvey<'plan>,
	basis: &Basis,
	unit_key: &UnitKey,
	is_wanted: impl Fn(usize, &SurveyedFile<'plan>) -> bool,
) -> io::Result<Vec<Unit<'plan>>> {
	let file_list: Vec<(usize, &'plan SurveyedFile<'plan>)> = survey
		.position_list
		.iter()
		.filter_map(|position| Some((*position, survey.file(*position)?)))
		.filter(|(position, file)| is_wanted(*position, file))
		.collect();
	let state_list = file_state_list(survey, basis, &file_list)?;
	Ok(file_list
		.into_iter()
		.zip(&state_list)
		.map(|((position, file), state)| Unit {
			key: unit_key.file(survey, position, file, state),
			place: UnitPlace::File(position, file.path),
		})
		.collect())
}

fn folder_unit_list<'plan>(
	survey: &CheckSurvey<'plan>,
	unit_key: &UnitKey,
	is_wanted: impl Fn(&Path) -> bool,
) -> Vec<Unit<'plan>> {
	survey
		.unit_folder_list
		.iter()
		.filter(|folder| is_wanted(folder))
		.map(|folder| Unit {
			key: unit_key.whole(survey, Some(folder)),
			place: UnitPlace::Folder(folder),
		})
		.collect()
}

fn project_unit<'plan>(survey: &CheckSurvey<'plan>, unit_key: &UnitKey) -> Unit<'plan> {
	Unit {
		key: unit_key.whole(survey, None),
		place: UnitPlace::Project,
	}
}
