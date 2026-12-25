use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::FileRule;

fn error(text: &str) -> String {
	FileRule::new(&[text.to_owned()], &[]).unwrap_err()
}

fn left_by<'path>(exclude: &str, path_list: &[&'path str]) -> Vec<&'path str> {
	kept(
		&FileRule::new(&["**".to_owned()], &[exclude.to_owned()]).unwrap(),
		path_list,
	)
}

fn kept<'path>(rule: &FileRule, path_list: &[&'path str]) -> Vec<&'path str> {
	path_list
		.iter()
		.copied()
		.filter(|path| rule.selects(Path::new(path)))
		.collect()
}

fn selected<'path>(include: &str, path_list: &[&'path str]) -> Vec<&'path str> {
	kept(
		&FileRule::new(&[include.to_owned()], &[]).unwrap(),
		path_list,
	)
}

#[test]
fn double_star_beside_other_text_is_refused_with_the_right_form() {
	for (text, right) in [
		("src/**.rs", "src/**/*.rs"),
		("gen/**.rs/", "gen/**/*.rs"),
		("**.rs", "**/*.rs"),
		("a/**b/c", "a/**/*b/c"),
		("vendor**", "vendor*/**"),
		("a**b**c", "a*/**/*b*/**/*c"),
		("a/***", "a/**"),
		("{**.rs,b}", "**/*.rs"),
		("{a,b}**", "{a,b}*/**"),
	] {
		assert_eq!(
			error(text),
			format!(
				"pattern '{text}' holds '**' beside other text, where it would stop at '/', write '{right}'"
			)
		);
		drop(FileRule::new(&[right.to_owned()], &[]).unwrap());
	}
	let path_list = ["src/a.rs", "src/x/b.rs"];
	assert_eq!(selected("src/**/*.rs", &path_list), path_list);
}

#[test]
fn repeated_double_star_is_the_same_as_one() {
	let path_list = ["a/b", "a/b/c", "a", "b/a"];
	assert_eq!(selected("a/**/**", &path_list), ["a/b", "a/b/c"]);
	assert_eq!(selected("**/**", &path_list), path_list);
}

#[test]
fn star_that_is_a_letter_is_no_double_star() {
	assert_eq!(selected("/a\\**", &["a*b", "a*", "ab"]), ["a*b", "a*"]);
	assert_eq!(selected("/a[**]", &["a*", "ab"]), ["a*"]);
	assert_eq!(selected("/*\\a*", &["bac", "b/ac"]), ["bac"]);
}

#[test]
fn alternative_with_a_separator_is_a_pattern_of_its_own() {
	assert_eq!(
		selected("{src/,lib/}", &["src/a.sh", "lib/b.sh", "x/lib/c", "lib"]),
		["src/a.sh", "lib/b.sh", "x/lib/c"]
	);
	assert_eq!(
		left_by("{vendor/,dist/}", &["vendor/a", "dist/b", "c"]),
		["c"]
	);
	assert_eq!(
		left_by("a/{b,c/**}", &["a/b/x", "a/b", "a/c/y", "a/c", "x/a/b"]),
		["a/c", "x/a/b"]
	);
	assert_eq!(
		selected("{a,{b/c,d}}x", &["ax", "b/cx", "dx", "y/ax", "bx"]),
		["ax", "b/cx", "dx"]
	);
	assert_eq!(selected("{**,a}", &["b/c", "a"]), ["b/c", "a"]);
}

#[test]
fn alternative_without_wildcard_beside_one_with_it_names_a_directory() {
	assert_eq!(
		left_by("a/{b,c*}", &["a/b/x", "a/cd", "a/cd/x", "a/d"]),
		["a/cd/x", "a/d"]
	);
}

#[test]
fn too_many_alternatives_are_refused() {
	assert_eq!(
		error(&"{a/,b/}".repeat(40)),
		format!(
			"pattern '{text}' stands for more than 256 patterns, use fewer groups in braces",
			text = "{a/,b/}".repeat(40)
		)
	);
	assert!(error(&"{a/,b/}".repeat(9)).contains("256"));
	assert_eq!(
		selected(&"{a/,b/}".repeat(8), &["a/b/a/b/a/b/a/b/c", "a/c"]),
		["a/b/a/b/a/b/a/b/c"]
	);
}

#[test]
fn escaped_name_of_a_directory_covers_what_it_holds() {
	assert_eq!(
		left_by("app/\\[id\\]", &["app/[id]/page.tsx", "app/[id]", "app/i"]),
		["app/i"]
	);
	assert_eq!(selected("\\{a\\}", &["{a}/b", "a/b"]), ["{a}/b"]);
}

#[test]
fn wildcard_of_1_letter_takes_a_letter_of_several_bytes() {
	let path_list = [
		"b.sh",
		"\u{e9}.sh",
		"\u{20ac}.sh",
		"x/\u{1f600}.sh",
		"\u{e9}\u{e9}.sh",
	];
	let single = ["b.sh", "\u{e9}.sh", "\u{20ac}.sh", "x/\u{1f600}.sh"];
	assert_eq!(selected("?.sh", &path_list), single);
	assert_eq!(selected("[!a].sh", &path_list), single);
	assert_eq!(selected("[^]].sh", &path_list), single);
	assert_eq!(selected("??.sh", &path_list), ["\u{e9}\u{e9}.sh"]);
	assert_eq!(selected("?*.sh", &path_list), path_list);
	assert_eq!(left_by("?.sh", &path_list), ["\u{e9}\u{e9}.sh"]);
	assert_eq!(selected("[!b].sh", &["b.sh", "\n.sh"]), ["\n.sh"]);
	assert_eq!(selected("a?b", &["a/b", "a-b"]), ["a-b"]);
}

#[test]
fn directory_named_with_a_wildcard_of_1_letter() {
	let path_list = ["\u{e9}/a", "b/a/c", "\u{e9}", "bb/a"];
	assert_eq!(selected("/?/", &path_list), ["\u{e9}/a", "b/a/c"]);
	assert_eq!(selected("?/a", &path_list), ["\u{e9}/a", "b/a/c"]);
	assert_eq!(selected("?/**", &path_list), ["\u{e9}/a", "b/a/c"]);
	assert_eq!(selected("?/**", &["b/x\ny"]), ["b/x\ny"]);
}

#[test]
fn wildcard_of_1_letter_on_a_path_that_is_not_utf8() {
	let rule = FileRule::new(&["caf?.sh".to_owned()], &[]).unwrap();
	assert!(rule.selects(Path::new(OsStr::from_bytes(b"caf\xe9.sh"))));
	assert!(!rule.selects(Path::new(OsStr::from_bytes(b"caf\xe9\xe9.sh"))));
}

#[test]
fn class_that_could_never_do_what_it_says_is_refused() {
	assert_eq!(
		error("a[b/]c"),
		"pattern 'a[b/]c' holds '/' between [ and ], where it never matches"
	);
	assert!(error("[[:digit:]\u{e9}]").contains("outside of ASCII"));
	assert!(error("[]\u{e9}]").contains("outside of ASCII"));
	assert_eq!(selected("\\[\u{e9}]", &["[\u{e9}]"]), ["[\u{e9}]"]);
	assert_eq!(selected("[[:digit:]a]", &["1", "a", "b"]), ["1", "a"]);
	assert_eq!(selected("[]a]", &["]", "a", "b"]), ["]", "a"]);
}
