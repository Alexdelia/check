use std::path::Path;

use crate::{Finding, Parsed};

fn located(path_list: &[&str], root: &str, directory: &str) -> Vec<String> {
	Parsed {
		error_line: None,
		finding_list: path_list
			.iter()
			.map(|path| Finding::error("x").at(*path))
			.collect(),
		refusal: None,
		skipped: None,
		text: "kept".to_owned(),
	}
	.located(Path::new(root), Path::new(directory))
	.finding_list
	.iter()
	.map(Finding::place)
	.collect()
}

#[test]
fn path_becomes_relative_to_root() {
	let path_list = ["./src/../a.rs", "/repo/crate/x/b.rs", "../c.rs", "/repo"];
	assert_eq!(
		located(&path_list, "/repo/./", "/repo/crate"),
		["crate/a.rs", "crate/x/b.rs", "c.rs", "."]
	);
}

#[test]
fn path_outside_of_root_stays_absolute() {
	let path_list = ["/repository/a.rs", "../../b.rs", "/repo/../c.rs"];
	assert_eq!(
		located(&path_list, "/repo", "/repo/crate"),
		["/repository/a.rs", "/b.rs", "/c.rs"]
	);
}

#[test]
fn same_place_written_twice_is_1_finding() {
	assert_eq!(
		located(&["a.rs", "/repo/a.rs", "./a.rs"], "/repo", "/repo"),
		["a.rs"]
	);
}

#[test]
fn finding_without_path_and_text_are_kept() {
	let parsed = Parsed {
		error_line: None,
		finding_list: vec![Finding::error("x").line(3)],
		refusal: None,
		skipped: None,
		text: "kept".to_owned(),
	};
	assert_eq!(
		parsed
			.clone()
			.located(Path::new("/repo"), Path::new("/repo")),
		parsed
	);
}
