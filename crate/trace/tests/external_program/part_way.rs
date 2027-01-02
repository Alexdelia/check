use std::fs;
use std::sync::Arc;

use proptest::collection::vec;
use proptest::prelude::{Just, ProptestConfig, Strategy, prop_oneof, proptest};
use proptest::sample::select;
use trace::{Cut, Part};

use crate::part_shape::{expected_shape, shape};
use crate::part_sum::assert_sum;
use crate::project::Project;

const COMPILE: &str = "mkdir -p ignored/document && ln -s document ignored/way-to-document && cc -pthread -o ignored/way ignored/way.c";
const SOURCE: &str = include_str!("../fixture/part_way.c");
const WAY_LIST: [&str; 22] = [
	"ab",
	"aF(b!c)F(d!e)f",
	"aF(bF(c)!d)e",
	"a!b!c",
	"a!aF(a)a",
	"T(a!b)c",
	"aT(F(b!c))d",
	"aD(b)c!d",
	"aD(b!c)d",
	"aK(b)c",
	"a!F(bSD(c)d)e",
	"a!P(bK(cF(d)))e",
	"aC(b!c)d",
	"aF(V(b!c)P(d))e",
	"aX(b!c)",
	"a!Y(b!c)",
	"aF(SO(b)!c)d!e",
	"F(^a)b",
	"a~b",
	"aP(#bF(c))P(d)V(#eP(f))g",
	"aF(!X(#bY(#c)))d",
	"LF(L!LaL)L!Lb",
];

fn cut(project: &Project, has_document: bool) -> Cut {
	Cut {
		document_folder: has_document.then(|| project.path("ignored/document")),
		start_rule: Some(Arc::new(|start| {
			start.argument_list[1].as_encoded_bytes().starts_with(b"#")
		})),
	}
}

fn parts_of(project: &Project, program: &str, has_document: bool) -> Vec<Part> {
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut(project, has_document)),
		&project.path("ignored/way"),
		&[program],
	);
	assert!(captured.passed(), "{program}: {captured:?}");
	assert_eq!(report.changed_list, [], "{program}");
	assert_sum(
		&project.watched_trace(),
		&report.part_list,
		&project.path("ignored/document"),
	);
	report.part_list
}

fn project() -> Project {
	let project = Project::with_supervisor();
	project.write("ignored/way.c", SOURCE);
	for name in 'a'..='z' {
		project.write(&format!("folder/{name}"), "good\n");
	}
	assert!(project.passes(COMPILE));
	project
}

fn program() -> impl Strategy<Value = String> {
	let look = select(vec!["a", "b", "c", "L"]).prop_map(str::to_owned);
	let step = prop_oneof![4 => look, 2 => Just("!".to_owned()), 1 => Just("F(S)".to_owned())];
	step.prop_recursive(3, 12, 4, |inner| {
		let orphan = vec(select(vec!["a", "b", "c", "L"]), 0..4).prop_map(|list| list.concat());
		let body = vec(inner, 0..4).prop_map(|step_list| step_list.concat());
		prop_oneof![
			(select(vec!["C", "F", "O", "T"]), body.clone())
				.prop_map(|(way, content)| format!("{way}({content})")),
			(select(vec!["P", "V"]), select(vec!["", "#"]), body.clone())
				.prop_map(|(way, start, content)| format!("{way}({start}{content})")),
			(select(vec!["D", "K"]), orphan).prop_map(|(way, content)| format!("{way}({content})")),
			(
				body.clone(),
				select(vec!["X", "Y"]),
				select(vec!["", "#"]),
				body
			)
				.prop_map(|(before, way, start, content)| format!(
					"F({before}{way}({start}{content}))"
				)),
		]
	})
}

#[test]
fn every_way_to_start_a_process_ends_in_the_right_part() {
	let project = project();
	for program in WAY_LIST {
		for has_document in [false, true] {
			let part_list = parts_of(&project, program, has_document);
			assert_eq!(
				shape(&project, &part_list),
				expected_shape(program, has_document, 0),
				"{program} {has_document}"
			);
		}
	}
	assert!(
		fs::read_dir(project.path("ignored/document"))
			.unwrap()
			.count()
			> 10
	);
}

#[test]
fn arbitrary_program_is_divided_as_the_model_says() {
	let project = project();
	proptest!(ProptestConfig { cases: 24, failure_persistence: None, ..ProptestConfig::default() }, |(step_list in vec(program(), 1..6))| {
		let whole = step_list.concat();
		let part_list = parts_of(&project, &whole, true);
		let found = shape(&project, &part_list);
		let orphan_count = whole.matches(['D', 'K']).count();
		let possible_list: Vec<String> = (0..1 << orphan_count)
			.map(|unknown_orphan_set| expected_shape(&whole, true, unknown_orphan_set))
			.collect();
		assert!(possible_list.contains(&found), "{whole}: {found} {possible_list:?}");
	});
}

#[test]
fn orphan_counts_for_every_part_when_its_parent_is_not_sure() {
	let project = project();
	for (program, unknown_orphan_set) in [
		("a!K(b)c", 1),
		("aK(b)!c", 0),
		("F(D(a)X(!))", 1),
		("a!P(bK(c))d", 0),
		("a!D(D(b))F(c!)", 3),
	] {
		let part_list = parts_of(&project, program, true);
		assert_eq!(
			shape(&project, &part_list),
			expected_shape(program, true, unknown_orphan_set),
			"{program}"
		);
	}
}

#[test]
fn part_of_a_process_without_a_known_parent_is_not_complete() {
	let project = project();
	let part_list = parts_of(&project, "a!K(b!c)d", true);
	let (known_list, orphan_list): (Vec<&Part>, Vec<&Part>) = part_list
		.iter()
		.partition(|part| part.process == part_list[0].process);
	assert_eq!((known_list.len(), orphan_list.len()), (2, 2));
	for part in orphan_list {
		assert_eq!(part.parent, None);
		assert!(!part.is_complete());
	}
	for part in known_list {
		assert!(part.is_complete());
		for name in ["folder/b", "folder/c"] {
			assert!(part.trace.access_map.contains_key(&project.path(name)));
		}
	}
}
