use trace::{Access, Cut, Part, Trace};

use crate::part_sum::assert_sum;
use crate::project::Project;

const LOOK: &str = "look() { [ -e \"$1\" ] || :; }; cut() { echo >\"document/$BASHPID.json\"; }; ";
const MADE: &str = "ln -s \"$PWD/data\" link";

fn divided(script: &str) -> (Project, Vec<Part>) {
	let project = Project::with_supervisor();
	for name in ["data/there", "document/keep", "link-folder/keep"] {
		project.write(name, "a\n");
	}
	let cut = Cut {
		document_folder: Some(project.path("document")),
		start_rule: None,
	};
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut),
		project.shell(),
		&["-c", &[LOOK, script].concat()],
	);
	assert!(captured.passed(), "{script}: {captured:?}");
	assert_sum(
		&project.watched_trace(),
		&report.part_list,
		&project.path("document"),
	);
	for part in &report.part_list {
		assert!(part.is_complete(), "{script}");
	}
	(project, report.part_list)
}

fn access(project: &Project, trace: &Trace, name: &str) -> Option<Access> {
	trace.access_map.get(&project.path(name)).copied()
}

#[test]
fn what_a_child_looks_for_behind_a_link_of_its_part_is_an_input() {
	for look in [
		"(look link/missing)",
		"(: & look link/missing; :)",
		"bash -c '[ -e link/missing ] || :'",
	] {
		let (project, part_list) = divided(&format!("{MADE}; {look}; rm link"));
		let [part] = part_list.as_slice() else {
			panic!("{part_list:?}")
		};
		assert_eq!(
			access(&project, &part.trace, "data/missing"),
			Some(Access::Absent)
		);
		let recorded = project.recorded(&part.trace);
		assert_eq!(project.difference(&recorded), None);
		project.write("data/missing", "a\n");
		assert!(project.difference(&recorded).is_some(), "{look}");
	}
}

#[test]
fn link_made_before_a_cut_is_an_input_after_it() {
	let (project, part_list) = divided(&format!("{MADE}; cut; look link/missing"));
	let [_, after] = part_list.as_slice() else {
		panic!("{part_list:?}")
	};
	let recorded = project.recorded(&after.trace);
	assert_eq!(project.difference(&recorded), None);
	project.write("data/missing", "a\n");
	assert!(project.difference(&recorded).is_some());
	project.remove("data/missing");
	assert_eq!(project.difference(&recorded), None);
	project.link("link-folder", "link");
	assert!(project.difference(&recorded).is_some());
}

#[test]
fn link_removed_by_a_child_leads_nowhere_any_more() {
	let script = format!("{MADE}; cat link/there; (rm link); mkdir link; look link/missing");
	let (project, part_list) = divided(&script);
	assert_eq!(access(&project, &part_list[0].trace, "data/missing"), None);
}
