use trace::{Access, Cut, Part};

use crate::part_sum::assert_sum;
use crate::project::Project;

const CALL_LIST: [&str; 2] = ["clone", "clone3"];
const FOUR_FILES: &str =
	"(: <a); cut() { echo >\"document/$BASHPID.json\"; }; cut; : <b; cut; : <c; cut; : <d";
const NAME_LIST: [&str; 4] = ["a", "b", "c", "d"];
const SOURCE: &str = include_str!("../fixture/clone_way.c");

fn divided(project: &Project, script: &str) -> Vec<Part> {
	let cut = Cut {
		document_folder: Some(project.path("document")),
		start_rule: None,
	};
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut),
		project.shell(),
		&["-c", script],
	);
	assert!(captured.passed(), "{script}: {captured:?}");
	assert_sum(
		&project.watched_trace(),
		&report.part_list,
		&project.path("document"),
	);
	report.part_list
}

fn project() -> Project {
	let project = Project::with_supervisor();
	for name in NAME_LIST {
		project.write(name, "a\n");
	}
	project.write("document/keep", "");
	project
}

fn read_list(project: &Project, part: &Part) -> Vec<&'static str> {
	NAME_LIST
		.into_iter()
		.filter(|name| part.access(&project.path(name)) == Some(Access::Read))
		.collect()
}

fn with_program() -> Project {
	let project = project();
	project.write("clone_way.c", SOURCE);
	assert!(project.passes("cc -o clone-way clone_way.c"));
	project
}

#[test]
fn child_given_to_the_parent_of_its_starter_counts_where_it_was_started() {
	let project = with_program();
	for call in CALL_LIST {
		let part_list = divided(&project, &format!("exec ./clone-way sibling {call}"));
		let starter = part_list
			.iter()
			.find(|part| part.parent.is_some() && part.number == 0)
			.unwrap();
		assert_eq!(read_list(&project, starter), ["a", "b"], "{call}");
	}
}

#[test]
fn file_opened_with_shared_descriptors_counts_where_it_is_read() {
	let project = with_program();
	for call in CALL_LIST {
		let part_list = divided(&project, &format!("exec ./clone-way descriptor {call}"));
		let last = part_list
			.iter()
			.rfind(|part| part.process == part_list[0].process)
			.unwrap();
		assert_eq!((last.number, last.is_complete()), (1, true), "{call}");
		assert_eq!(read_list(&project, last), ["a", "b"], "{call}");
	}
}

#[test]
fn plain_fork_shares_no_descriptor() {
	let project = project();
	let part_list = divided(&project, FOUR_FILES);
	let found: Vec<Vec<&str>> = part_list
		.iter()
		.map(|part| read_list(&project, part))
		.collect();
	assert_eq!(found, [["a"], ["b"], ["c"], ["d"]]);
}
