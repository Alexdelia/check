use std::path::Path;

use crate::FILE_NAME;
use crate::preset::test_support::Request;
use crate::test_support::sample_load::load_repository;

fn follows(argument: &[&str]) -> bool {
	Request::default()
		.argument(argument)
		.reach("shellcheck")
		.neighbour
}

fn follows_with(path: &str, text: &str) -> bool {
	Request::default()
		.file(path, text)
		.listed()
		.reach("shellcheck")
		.neighbour
}

#[test]
fn flag_to_follow_sources_is_seen_in_each_of_its_forms() {
	for argument in [
		&["-x"][..],
		&["-ax"],
		&["--external-sources"],
		&["--ex"],
		&["--shell=bash", "-x"],
	] {
		assert!(follows(argument), "{argument:?}");
	}
	for argument in [
		&["--shell=bash"][..],
		&["-sx"],
		&["-exclude"],
		&["--exclude=SC1091"],
		&["--enable=all"],
		&[],
	] {
		assert!(!follows(argument), "{argument:?}");
	}
}

#[test]
fn configuration_to_follow_sources_is_seen_wherever_it_is() {
	let on = "shell=bash\nexternal-sources=true # follow\n";
	assert!(follows_with(".shellcheckrc", on));
	assert!(follows_with("dx/deep/shellcheckrc", on));
	assert!(!follows_with(".shellcheckrc", "external-sources=false\n"));
	assert!(!follows_with(".shellcheckrc", "# external-sources=true\n"));
	assert!(!follows_with("note.txt", on));
	let given = Request::default()
		.config("dx/rc")
		.file("dx/rc", on)
		.reach("shellcheck");
	assert!(given.neighbour);
}

#[test]
fn followed_file_is_an_input() {
	let load = |rc: &str| {
		load_repository(&[
			(FILE_NAME, "[check.shellcheck]\nexclude = [\"raw.sh\"]\n"),
			(".shellcheckrc", rc),
		])
		.unwrap()
		.check_list
		.remove(0)
	};
	let input = load("external-sources=true\n").input.unwrap();
	for path in ["lib/a.sh", "raw.sh", "b.bash"] {
		assert!(input.selects(Path::new(path)), "{path}");
	}
	assert!(!input.selects(Path::new("a.py")));
	assert!(input.needs_shebang(Path::new("bin/tool"), true));
	assert!(load("").input.is_none());
}
