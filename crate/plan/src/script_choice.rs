use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

use setting::{FileRule, may_be_script};
use tree::{Entry, EntryKind};

use crate::survey::{Survey, SurveyedFile};

type Head = Option<Vec<u8>>;

#[derive(Debug, Default)]
pub(crate) struct ScriptChoice {
	head_map: OnceLock<HashMap<usize, Head>>,
}

impl ScriptChoice {
	fn head<'choice>(&'choice self, survey: &Survey<'_>, position: usize) -> Option<&'choice Head> {
		self.head_map
			.get_or_init(|| {
				let (position_list, script_list): (Vec<usize>, Vec<(&Path, &Entry)>) = survey
					.file_list
					.iter()
					.enumerate()
					.filter(|(_, file)| is_candidate(file))
					.map(|(place, file)| (place, (file.path, file.entry)))
					.unzip();
				position_list
					.into_iter()
					.zip(survey.head_list(&script_list))
					.collect()
			})
			.get(&position)
	}

	pub(crate) fn is_chosen(
		&self,
		survey: &Survey<'_>,
		rule: &FileRule,
		position: usize,
		file: &SurveyedFile<'_>,
	) -> bool {
		rule.needs_shebang(file.path, is_executable(file.entry))
			&& self.head(survey, position).is_some_and(|head| {
				head.as_deref()
					.is_none_or(|text| rule.shebang_selects(text))
			})
	}

	pub(crate) fn is_left_out(
		&self,
		survey: &Survey<'_>,
		rule: &FileRule,
		position: usize,
		file: &SurveyedFile<'_>,
	) -> bool {
		rule.leaves_script_out(file.path, is_executable(file.entry))
			&& self
				.known_head(survey, position)
				.is_some_and(|head| rule.shebang_selects(head) || rule.passes_on(head))
	}

	#[cfg(test)]
	pub(crate) fn is_read(&self) -> bool {
		self.head_map.get().is_some()
	}

	pub(crate) fn is_sound(&self) -> bool {
		self.head_map
			.get()
			.is_none_or(|head_map| head_map.values().all(Option::is_some))
	}

	pub(crate) fn is_unknown(
		&self,
		survey: &Survey<'_>,
		rule: &FileRule,
		position: usize,
		file: &SurveyedFile<'_>,
	) -> bool {
		rule.needs_shebang(file.path, is_executable(file.entry))
			&& self
				.known_head(survey, position)
				.is_some_and(|head| rule.passes_on(head))
	}

	fn known_head<'choice>(
		&'choice self,
		survey: &Survey<'_>,
		position: usize,
	) -> Option<&'choice [u8]> {
		self.head(survey, position)?.as_deref()
	}
}

pub(crate) fn is_candidate(file: &SurveyedFile<'_>) -> bool {
	file.entry.kind.is_regular() && may_be_script(file.path, is_executable(file.entry))
}

pub(crate) fn is_executable(entry: &Entry) -> bool {
	entry.kind == EntryKind::Executable
}
