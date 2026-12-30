use std::io;

use setting::{Check, OwnGlob};

use crate::literal_input::{ignored_value, literal_path};
use crate::survey::Survey;

pub(crate) fn idle_glob_list(check: &Check, survey: &Survey<'_>) -> io::Result<Vec<String>> {
	let mut warning_list = Vec::new();
	for glob in &check.glob_list {
		if !matches_something(glob, survey)? {
			warning_list.push(format!(
				"{source}:{line}: check.{name}: '{pattern}' matches no file",
				line = glob.line,
				name = check.name,
				pattern = glob.pattern,
				source = glob.source.display(),
			));
		}
	}
	Ok(warning_list)
}

fn matches_something(glob: &OwnGlob, survey: &Survey<'_>) -> io::Result<bool> {
	if survey
		.inside(&glob.rule)
		.any(|(_, file)| glob.rule.selects_kept(file.path))
	{
		return Ok(true);
	}
	literal_path(&glob.pattern).map_or(Ok(false), |path| {
		ignored_value(&path, survey).map(|value| value.is_some())
	})
}
