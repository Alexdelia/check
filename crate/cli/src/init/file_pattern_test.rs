use std::path::Path;

use setting::FileRule;

use super::file_pattern::glob_list;

const PATH_LIST: [&str; 12] = [
	"Cargo.lock",
	"a.md",
	"a.rs",
	"axrs",
	"doc/a.md",
	"doc/deep/b.rs",
	"docs/a.md",
	"src/Cargo.lock",
	"src/a.rs",
	"src/a.rs.orig",
	"x/doc/a.md",
	"xsrc/a.rs",
];

fn selected(expression: &str) -> Vec<&'static str> {
	let include = glob_list(expression).expect("not understood");
	let rule = FileRule::new(&include, &[]).expect("not a glob");
	PATH_LIST
		.into_iter()
		.filter(|path| rule.selects(Path::new(path)))
		.collect()
}

#[test]
fn an_extension() {
	assert_eq!(
		selected(r"\.rs$"),
		["a.rs", "doc/deep/b.rs", "src/a.rs", "xsrc/a.rs"]
	);
}

#[test]
fn a_folder_from_the_root() {
	assert_eq!(selected("^doc/"), ["doc/a.md", "doc/deep/b.rs"]);
	assert_eq!(selected("^doc"), ["doc/a.md", "doc/deep/b.rs", "docs/a.md"]);
}

#[test]
fn an_exact_file() {
	assert_eq!(selected(r"^Cargo\.lock$"), ["Cargo.lock"]);
	assert_eq!(
		selected(r"(^|/)Cargo\.lock$"),
		["Cargo.lock", "src/Cargo.lock"]
	);
}

#[test]
fn alternatives() {
	assert_eq!(selected(r"^(src|xsrc)/.*\.rs$"), ["src/a.rs", "xsrc/a.rs"]);
	assert_eq!(
		selected(r"(?x)^( src/a\.rs | a\.md )$"),
		["a.md", "src/a.rs"]
	);
	assert_eq!(selected(r"^src/[^/]*\.rs$"), ["src/a.rs"]);
}

#[test]
fn text_in_the_middle_matches_anywhere() {
	assert_eq!(selected("doc/a"), ["doc/a.md", "x/doc/a.md"]);
}

#[test]
fn everything() {
	assert_eq!(selected(".*").len(), PATH_LIST.len());
}

#[test]
fn what_no_glob_can_say_is_refused() {
	for expression in [
		r"\d+\.rs$",
		"^(?!src/)",
		"a{2}",
		"[a-z]+",
		"(a",
		"a)",
		"*a",
		"(ab)*",
		"a$b",
	] {
		assert_eq!(glob_list(expression), None, "{expression}");
	}
}
