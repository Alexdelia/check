use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Component, Path, PathBuf};

use setting::Kind;

use crate::check_survey::CheckSurvey;
use crate::named_file::under_root;
use crate::repo_path::inside;

const FEW: usize = 4;
const DESCRIPTOR_FOLDER: &str = "fd";
const PROCESS_FOLDER: &str = "/proc";
const STREAM_LIST: [&str; 4] = ["/dev/fd", "/dev/stderr", "/dev/stdin", "/dev/stdout"];

#[derive(Debug)]
pub(crate) struct RunFolder<'plan> {
	folder_list: Vec<&'plan Path>,
	survey: &'plan CheckSurvey<'plan>,
}

impl<'plan> RunFolder<'plan> {
	fn holding(&self, name: &Path) -> Vec<&'plan Path> {
		let is_plain = matches!(name.components().next(), Some(Component::Normal(_)));
		if self.folder_list.len() <= FEW || !is_plain {
			return self.folder_list.clone();
		}
		let survey = self.survey.survey;
		let found: BTreeSet<usize> = survey.name_index().folder_list(name).into_iter().collect();
		self.folder_list
			.iter()
			.copied()
			.filter(|folder| {
				survey
					.folder(folder)
					.is_none_or(|position| found.contains(&position))
			})
			.collect()
	}

	pub(crate) fn inside_list(&self, name: &str) -> Vec<PathBuf> {
		let relative = Path::new(name);
		if let Some(rooted) = under_root(relative, self.survey.survey.view.worktree) {
			return inside(Path::new(""), rooted)
				.into_iter()
				.filter(|path| !path.as_os_str().is_empty())
				.collect();
		}
		self.holding(relative)
			.into_iter()
			.filter_map(|folder| inside(folder, relative))
			.filter(|path| !path.as_os_str().is_empty())
			.collect()
	}

	pub(crate) fn of(survey: &'plan CheckSurvey<'plan>) -> Self {
		let directory = survey.check.directory.as_path();
		let folder_list = if survey.is_directory_unit() {
			survey.unit_folder_list.clone()
		} else if matches!(survey.check.kind, Kind::Format(_)) {
			survey
				.file_iter()
				.map(|file| file.folder)
				.collect::<BTreeSet<_>>()
				.into_iter()
				.filter_map(|position| survey.survey.folder_list.get(position))
				.map(|folder| folder.path)
				.chain([directory])
				.collect()
		} else {
			survey
				.check
				.folder_set
				.iter()
				.map(PathBuf::as_path)
				.filter(|folder| *folder != directory)
				.chain([directory])
				.collect()
		};
		Self {
			folder_list,
			survey,
		}
	}

	pub(crate) fn outside_list(&self, name: &str) -> Vec<PathBuf> {
		let path = Path::new(name);
		let root = self.survey.survey.view.worktree;
		if let Some(rooted) = under_root(path, root) {
			return if inside(Path::new(""), rooted).is_some() {
				Vec::new()
			} else {
				vec![root.join(rooted)]
			};
		}
		if path.is_absolute() {
			return if is_stream(path) {
				Vec::new()
			} else {
				vec![path.to_path_buf()]
			};
		}
		if !matches!(path.components().next(), Some(Component::ParentDir)) {
			return Vec::new();
		}
		self.folder_list
			.iter()
			.filter(|folder| inside(folder, path).is_none())
			.map(|folder| root.join(folder).join(path))
			.collect()
	}
}

fn is_descriptor(path: &Path) -> bool {
	path.strip_prefix(PROCESS_FOLDER)
		.is_ok_and(|inner| inner.iter().nth(1) == Some(OsStr::new(DESCRIPTOR_FOLDER)))
}

fn is_stream(path: &Path) -> bool {
	STREAM_LIST.iter().any(|stream| path.starts_with(stream))
		|| is_descriptor(path)
		|| fs::metadata(path).is_ok_and(|found| !found.is_file() && !found.is_dir())
}
