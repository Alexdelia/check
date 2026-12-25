use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use capture::{Call, StepEnd};
use proptest::collection::vec;
use proptest::option::{of, weighted};
use proptest::prelude::*;
use verdict::{JudgeEnd, Judgment, Subject};

use crate::test_support::{Bench, FakeTool, file_list_of, ran};

const SILENT: u8 = 0;
const NAMED: u8 = 1;
const NAMED_ELSEWHERE: u8 = 2;
const WARNED: u8 = 3;

#[derive(Clone, Debug)]
struct Project {
	bad_list: Vec<Option<u8>>,
	exits_zero: bool,
	file_limit: Option<usize>,
	permit_count: usize,
	variant_count: usize,
}

impl Project {
	fn answer(&self, call: &Call) -> StepEnd {
		let mut output = String::new();
		let mut has_bad = false;
		let mut has_unnamed = false;
		for name in file_list_of(call) {
			let Some(position) = position(&name) else {
				continue;
			};
			let line = match self.bad_list[position] {
				None if position.is_multiple_of(3) => format!("{name}:2: warning: only a word\n"),
				None => continue,
				Some(NAMED) => format!("{name}:1: error: broken\n"),
				Some(NAMED_ELSEWHERE) => "shared/library:1: error: broken\n".to_owned(),
				Some(WARNED) => format!("{name}:1: warning: not said to be an error\n"),
				Some(_) => String::new(),
			};
			let is_bad = self.bad_list[position].is_some();
			has_bad |= is_bad;
			has_unnamed |= is_bad && matches!(self.bad_list[position], Some(SILENT | WARNED));
			output.push_str(&line);
		}
		let code = i32::from(has_bad && (has_unnamed || !self.exits_zero));
		ran(code, &output)
	}

	fn bad_set(&self) -> BTreeSet<Subject> {
		self.subject_set(true)
	}

	fn judged(&self) -> Judgment {
		let mut bench = Bench::new(&["tool", "{variant}"], Vec::new());
		bench.subject_list = (0..self.bad_list.len()).map(subject).collect();
		bench.permit_count = self.permit_count;
		bench.command.file_limit = self.file_limit;
		bench.command.variant_list = (0..self.variant_count)
			.map(|number| vec![format!("--variant-{number}")])
			.collect();
		bench.judge(&FakeTool::new(|call| self.answer(call)))
	}

	fn subject_set(&self, is_bad: bool) -> BTreeSet<Subject> {
		(0..self.bad_list.len())
			.filter(|position| self.bad_list[*position].is_some() == is_bad)
			.map(subject)
			.collect()
	}
}

fn position(name: &str) -> Option<usize> {
	name.strip_prefix("file-")?
		.strip_suffix(".sh")?
		.parse()
		.ok()
}

fn project() -> impl Strategy<Value = Project> {
	(
		vec(weighted(0.3, 0_u8..4_u8), 1..14),
		any::<bool>(),
		of(1_usize..6),
		1_usize..5,
		1_usize..3,
	)
		.prop_map(
			|(bad_list, exits_zero, file_limit, permit_count, variant_count)| Project {
				bad_list,
				exits_zero,
				file_limit,
				permit_count,
				variant_count,
			},
		)
}

fn subject(position: usize) -> Subject {
	let mut name = String::new();
	write!(name, "file-{position}.sh").unwrap();
	Subject::File(PathBuf::from(name))
}

proptest! {
	#[test]
	fn exactly_the_bad_files_fail(project in project()) {
		let judgment = project.judged();
		let failed_set: BTreeSet<Subject> = judgment
			.failed_list
			.iter()
			.map(|unit| unit.subject.clone())
			.collect();
		let passed_set: BTreeSet<Subject> = judgment.passed_list.iter().cloned().collect();
		prop_assert_eq!(judgment.passed_list.len(), passed_set.len());
		if judgment.end == JudgeEnd::Judged {
			prop_assert_eq!(failed_set, project.bad_set());
			prop_assert_eq!(passed_set, project.subject_set(false));
		} else {
			prop_assert!(project.variant_count > 1);
			prop_assert!(failed_set.is_subset(&project.bad_set()));
			prop_assert!(passed_set.is_subset(&project.subject_set(false)));
		}
	}
}
