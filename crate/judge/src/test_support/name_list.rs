use std::path::Path;

use verdict::{Judgment, Subject};

pub(crate) fn failed_name_list(judgment: &Judgment) -> Vec<String> {
	judgment
		.failed_list
		.iter()
		.map(|unit| name(&unit.subject))
		.collect()
}

fn name(subject: &Subject) -> String {
	subject
		.path()
		.unwrap_or_else(|| Path::new("project"))
		.to_string_lossy()
		.into_owned()
}

pub(crate) fn passed_name_list(judgment: &Judgment) -> Vec<String> {
	judgment.passed_list.iter().map(name).collect()
}
