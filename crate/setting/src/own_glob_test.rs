use std::path::Path;

use crate::test_support::sample_load::{load_list, only_check};
use crate::{FILE_NAME, OwnGlob};

const OWN: &str = concat!(
	"[check.x]\n",
	"command = [\"x\"]\n",
	"file = [\"*.sh\", \"!raw.sh\"]\n",
	"input = [\n\t\"lib/**\",\n]\n",
);

fn place(glob: &OwnGlob) -> String {
	format!(
		"{path}:{line} {pattern}",
		line = glob.line,
		path = glob.source.display(),
		pattern = glob.pattern
	)
}

#[test]
fn own_pattern_keeps_its_place_and_what_it_matches() {
	let check = only_check(OWN);
	let place_list: Vec<String> = check.glob_list.iter().map(place).collect();
	assert_eq!(
		place_list,
		[
			"check.toml:3 *.sh",
			"check.toml:3 !raw.sh",
			"check.toml:5 lib/**"
		]
	);
	assert!(check.glob_list[0].rule.selects(Path::new("a/b.sh")));
	assert!(check.glob_list[1].rule.selects(Path::new("raw.sh")));
	assert!(!check.glob_list[1].rule.selects(Path::new("b.sh")));
	assert!(check.glob_list[2].rule.selects(Path::new("lib/a")));
}

#[test]
fn own_pattern_of_another_file_keeps_that_file() {
	let project = load_list(&[
		(FILE_NAME, "extend = [\"shared.toml\"]\n"),
		("shared.toml", OWN),
	]);
	assert_eq!(
		place(&project.unwrap().check_list[0].glob_list[0]),
		"shared.toml:3 *.sh"
	);
}

#[test]
fn place_of_a_pattern_does_not_change_the_definition() {
	let moved = OWN.replace("file =", "\nfile =");
	assert_eq!(
		only_check(OWN).definition(),
		only_check(&moved).definition()
	);
	assert!(only_check("[check.shell-lint]\n").glob_list.is_empty());
	assert!(
		only_check("[check.x]\ncommand = [\"x\"]\ninput = \"recorded\"\n")
			.glob_list
			.is_empty()
	);
}
