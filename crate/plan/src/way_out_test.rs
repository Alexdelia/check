use std::path::Path;

use crate::test_support::bench::Bench;
use crate::way_out::way_out;

const HELP_END: &str = " counts only what it read";

fn told(input: &str, path_list: &[&str]) -> Option<String> {
	let bench = Bench::new(
		&format!("[check.a]\ncommand = [\"x\"]\n{input}"),
		&[("a.txt", "a")],
	);
	let workspace = bench.workspace();
	let text = way_out(
		workspace.project.check_list.first()?,
		path_list.iter().map(Path::new),
	)?;
	Some(text.strip_suffix(HELP_END)?.to_owned())
}

#[test]
fn file_name_is_told_once_and_a_folder_when_there_are_many() {
	let many: Vec<String> = (0..6_u8).map(|number| format!("src/{number}.rs")).collect();
	let mut many_list: Vec<&str> = many.iter().map(String::as_str).collect();
	many_list.extend(["src/deep/a.rs", "Cargo.toml", "/outside"]);
	for (path_list, expected) in [
		(
			vec!["rule.toml", "crate/one/rule.toml", "/outside/a"],
			Some("input = [\"!**\", \"rule.toml\"]"),
		),
		(
			many_list,
			Some("input = [\"!**\", \"Cargo.toml\", \"src/\"]"),
		),
		(vec!["/outside"], None),
		(vec!["a*b"], None),
		(vec![], None),
	] {
		assert_eq!(told("", &path_list).as_deref(), expected, "{path_list:?}");
	}
}

#[test]
fn too_many_folders_are_not_told() {
	let many: Vec<String> = (0..6_u8)
		.map(|number| format!("{number}/{number}"))
		.collect();
	let path_list: Vec<&str> = many.iter().map(String::as_str).collect();
	assert_eq!(told("", &path_list), None);
}

#[test]
fn pattern_the_user_wrote_stays_and_has_the_last_word() {
	let told_with = |input: &str| told(input, &["a.txt", "log/a.txt"]);
	assert_eq!(
		told_with("input = [\"b\", \"!log/\"]\n").as_deref(),
		Some("input = [\"!**\", \"a.txt\", \"b\", \"!log/\"]")
	);
	assert_eq!(told_with("input = [\"!**\", \"b\"]\n"), None);
}
