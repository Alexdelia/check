use std::fs;
use std::path::Path;

use trace::{Access, RecordedInput, Unseen};

use crate::project::Project;

const SCRIPT: &str = r#"
read -r line <read_file
[ -s looked_at ] || exit 1
ls listed >listing
(
	cd "folder name" || exit 1
	[ ! -e missing ] || exit 1
	read -r line <deep
)
echo "$line" >output.draft
mv output.draft listed/output
"#;

const SOURCE_LIST: [(&str, &str); 5] = [
	("folder name/deep", "1\n"),
	("listed/one", "1\n"),
	("looked_at", "1\n"),
	("read_file", "1\n"),
	("run", SCRIPT),
];

fn recorded_run(project: Project) -> (Project, RecordedInput) {
	for (name, text) in SOURCE_LIST {
		project.write(name, text);
	}
	project.write("unrelated", "1\n");
	let trace = project.trace(&["run"]);
	assert_eq!(trace.unseen_list, Vec::<Unseen>::new());
	for own in ["listing", "listed/output", "output.draft"] {
		assert!(trace.written_set.contains(&project.path(own)), "{own}");
	}
	for own in ["listing", "output.draft"] {
		assert!(!trace.access_map.contains_key(&project.path(own)), "{own}");
	}
	let recorded = project.recorded(&trace);
	assert_eq!(project.difference(&recorded), None);
	(project, recorded)
}

#[test]
fn every_use_is_recorded_with_its_kind() {
	for traced in Project::with_each_tracer() {
		let (_project, recorded) = recorded_run(traced);
		let inside: Vec<_> = recorded
			.path_list()
			.filter(|entry| entry.0.is_relative())
			.collect();
		for expected in [
			("folder name", Access::Stat),
			("folder name/deep", Access::Read),
			("folder name/missing", Access::Absent),
			("listed", Access::List),
			("looked_at", Access::Stat),
			("read_file", Access::Read),
			("run", Access::Read),
		] {
			assert!(
				inside.contains(&(Path::new(expected.0), expected.1)),
				"{expected:?} {inside:?}"
			);
		}
		assert!(!recorded.touches(Path::new("unrelated")));
	}
}

#[test]
fn change_of_any_input_is_seen_and_undone() {
	for traced in Project::with_each_tracer() {
		let (project, recorded) = recorded_run(traced);
		for name in ["folder name/deep", "looked_at", "read_file", "run"] {
			let text = fs::read_to_string(project.path(name)).unwrap();
			project.write(name, "changed\n");
			assert_eq!(project.difference(&recorded).as_deref(), Some(name));
			project.write(name, &text);
			assert_eq!(project.difference(&recorded), None, "{name}");
		}
		for (name, input) in [
			("folder name/missing", "folder name/missing"),
			("listed/two", "listed"),
		] {
			project.write(name, "");
			assert_eq!(project.difference(&recorded).as_deref(), Some(input));
			project.remove(name);
			assert_eq!(project.difference(&recorded), None, "{name}");
		}
	}
}

#[test]
fn change_of_anything_else_leaves_the_record_valid() {
	for traced in Project::with_each_tracer() {
		let (project, recorded) = recorded_run(traced);
		for name in ["listed/one", "listing", "new", "unrelated"] {
			project.write(name, "changed\n");
			assert_eq!(project.difference(&recorded), None, "{name}");
		}
		project.remove("listed/output");
		assert_eq!(project.difference(&recorded), None);
	}
}
