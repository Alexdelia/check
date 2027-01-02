use std::iter;

use trace::{Cut, Part, Trace};

use crate::part_sum::assert_sum;
use crate::project::Project;

const BEGIN: &str = "exec 2>/dev/null; look() { [ -e \"$1\" ] || :; }; cut() { echo >\"document/$BASHPID.json\"; }; ";
const DEEPEST: u32 = 2;
const FILE_LIST: [&str; 8] = [
	"there", "two", "no1", "no2", "new", "l3", "in/there", "../c",
];
const FOLDER_STEP_LIST: [&str; 5] = [
	"mv -T f g",
	"mv -T g f",
	"mkdir -p f",
	"mkdir -p g",
	"mv --exchange -T l1 l2",
];
const LINK_LIST: [&str; 5] = ["l1", "l2", "f/l3", "l1/in", "f/up"];
const PLACE_LIST: [&str; 4] = ["l1", "l2", "f/l3", "g/l3"];
const TARGET_LIST: [&str; 8] = [
	"$PWD/data",
	"$PWD/other",
	"data",
	"../data",
	"l1",
	"$PWD/f",
	"l2",
	"data/there",
];

struct Dice(u64);

impl Dice {
	fn below(&mut self, count: usize) -> usize {
		self.0 = self
			.0
			.wrapping_mul(6_364_136_223_846_793_005)
			.wrapping_add(1_442_695_040_888_963_407);
		usize::try_from(self.0 >> 33_u32).unwrap().rem_euclid(count)
	}

	fn of(seed: u64) -> Self {
		Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15))
	}

	fn one_of(&mut self, list: &[&'static str]) -> &'static str {
		list[self.below(list.len())]
	}

	fn program(&mut self) -> String {
		let count = self.below(8).strict_add(10);
		let step_list: Vec<String> = iter::repeat_with(|| self.step(0)).take(count).collect();
		[BEGIN, &step_list.join("; "), "; :"].concat()
	}

	fn step(&mut self, depth: u32) -> String {
		let link = self.one_of(&LINK_LIST);
		let place = self.one_of(&PLACE_LIST);
		let file = self.one_of(&FILE_LIST);
		let choice = self.below(if depth < DEEPEST { 16 } else { 13 });
		match choice {
			0 | 1 => format!("ln -s {target} {link}", target = self.one_of(&TARGET_LIST)),
			2 => format!(
				"ln -sfn {target} {link}",
				target = self.one_of(&TARGET_LIST)
			),
			3 => format!("mv -T {link} {place}"),
			4 => format!("rm -f {link}"),
			5 | 6 => format!("look {link}/{file}"),
			7 => format!("cat {link}/{file} >/dev/null"),
			8 => format!("echo x >{link}/{file}"),
			9 => format!("rm -f {link}/{file}"),
			10 => self.one_of(&FOLDER_STEP_LIST).to_owned(),
			11 | 12 => "cut".to_owned(),
			13 => {
				let (first, last) = (
					self.step(depth.strict_add(1)),
					self.step(depth.strict_add(1)),
				);
				format!("({first}; {last})")
			}
			14 => {
				let (first, last) = (
					self.step(depth.strict_add(1)),
					self.step(depth.strict_add(1)),
				);
				format!("(cut; {first}; cut; {last})")
			}
			_ => format!("cat {link}/* >/dev/null"),
		}
	}
}

fn traced(program: &str) -> (Project, Trace, Vec<Part>) {
	let project = Project::with_supervisor();
	for name in [
		"c",
		"data/there",
		"data/two",
		"document/keep",
		"f/keep",
		"other/there",
	] {
		project.write(name, "a\n");
	}
	let cut = Cut {
		document_folder: Some(project.path("document")),
		start_rule: None,
	};
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut),
		project.shell(),
		&["-c", program],
	);
	assert!(captured.passed(), "{program}: {captured:?}");
	let whole = project.watched_trace();
	(project, whole, report.part_list)
}

fn assert_no_path_is_missing(seed: u64) {
	let program = Dice::of(seed).program();
	let (project, whole, part_list) = traced(&program);
	assert!(part_list.iter().all(Part::is_complete), "{program}");
	assert_sum(&whole, &part_list, &project.path("document"));
}

#[test]
fn file_removed_behind_an_own_link_is_in_a_part() {
	assert_no_path_is_missing(17);
}

#[test]
fn link_moved_behind_an_own_link_is_in_a_part() {
	assert_no_path_is_missing(121);
}

#[test]
fn file_above_an_own_link_is_in_a_part() {
	assert_no_path_is_missing(192);
}
