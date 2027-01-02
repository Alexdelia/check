use std::path::Path;

use setting::{Check, UnitRule};

use crate::Scope;
use crate::named_path::named_path_list;
use crate::survey::Survey;

const SEPARATOR: &str = ", ";
const SHELL_ADVICE: &str = "add '# shellcheck shell=bash' below the first line";

#[derive(Clone, Copy, Debug)]
pub(crate) struct UnjudgedScript<'plan> {
	pub check: &'plan Check,
	pub check_list: &'plan [Check],
	pub scope: &'plan Scope,
	pub survey: &'plan Survey<'plan>,
}

impl UnjudgedScript<'_> {
	fn is_judged_elsewhere(&self, position: usize) -> bool {
		self.check_list
			.iter()
			.filter(|other| {
				other.preset == self.check.preset
					&& other.name != self.check.name
					&& other.unit == UnitRule::File
			})
			.any(|other| {
				self.survey
					.unit_file_list(&other.file)
					.binary_search(&position)
					.is_ok()
			})
	}

	fn outside_text(&self) -> Option<String> {
		let (count, shown) = self.shown(self.survey.outside_script_list(&self.check.file))?;
		Some(format!(
			"check.{name}: {count} outside of 'file', not judged: {shown}; 'file' or 'exclude' can name {it}",
			count = counted(count),
			it = pronoun(count),
			name = self.check.name,
		))
	}

	fn shown(&self, position_list: Vec<usize>) -> Option<(usize, String)> {
		let path_list: Vec<&Path> = position_list
			.into_iter()
			.filter_map(|position| {
				let path = self.survey.file_list.get(position)?.path;
				let is_told = self.scope.whole.is_some() || self.scope.touched_set.contains(path);
				(is_told && !self.is_judged_elsewhere(position)).then_some(path)
			})
			.collect();
		let count = path_list.len();
		(count > 0).then(|| (count, named_path_list(path_list, SEPARATOR)))
	}

	fn unknown_text(&self) -> Option<String> {
		let (count, shown) = self.shown(self.survey.unknown_script_list(&self.check.file))?;
		let (kind, advice) = if self.check.file.reads_shell() {
			("shell", SHELL_ADVICE.to_owned())
		} else {
			(
				"program",
				format!("'file' can name {it}", it = pronoun(count)),
			)
		};
		Some(format!(
			"check.{name}: {count} with an unknown {kind} in the first line, not judged: {shown}; {advice}",
			count = counted(count),
			name = self.check.name,
		))
	}

	pub(crate) fn warning_list(&self) -> Vec<String> {
		let rule = &self.check.file;
		if self.check.unit != UnitRule::File || rule.shebang_list.is_empty() {
			return Vec::new();
		}
		[
			rule.script_folder
				.as_ref()
				.and_then(|_| self.outside_text()),
			self.unknown_text(),
		]
		.into_iter()
		.flatten()
		.collect()
	}
}

fn counted(count: usize) -> String {
	let noun = if count == 1 { "script" } else { "scripts" };
	format!("{count} {noun}")
}

const fn pronoun(count: usize) -> &'static str {
	if count == 1 { "it" } else { "them" }
}
