use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::PathRegex;

fn found(regex: &str, path: &str) -> bool {
	PathRegex::read(regex)
		.unwrap()
		.finds(Path::new(path))
		.unwrap()
}

#[test]
fn pattern_of_a_hook_file_is_searched_as_python_does() {
	for (regex, hit, miss) in [
		("^(examples/|b.txt)$", "b.txt", "examples/a.txt"),
		("^src/(?!api/).*_pb2", "src/a_pb2.py", "src/api/a_pb2.py"),
		(".*(?<!_pb2)\\.py$", "a.py", "a_pb2.py"),
		("(?x)^(\n  a/  # one\n  | b\\ c\n)", "b c", "bc"),
		("(?x)[ ]b", "a b", "ab"),
		(" \n(?x) a", "a", " \n"),
		("(?i)readme", "README", "read"),
		("(?i:R)EADME", "rEADME", "readme"),
		("(?x)a(?-x: b)", "a b", "ab"),
		("(?s)a.b", "a\nb", "ab"),
		("(?m)^b$", "a\nb\nc", "a\nbc"),
		("(?P<n>a)(?P=n)", "aa", "ab"),
		("(a)(b)\\2", "abb", "aba"),
		("(a)?(?(1)b|c)$", "ab", "b"),
		("(?#note)a", "a", "b"),
		("{{a", "{{a", "{a"),
		("^a{,2}$", "aa", "aaa"),
		("a{b}", "a{b}", "ab"),
		("\\_\\<\\-", "_<-", "_-"),
		("\\101\\x42\\u0043\\0", "ABC\0", "ABC"),
		("^[]a]+$", "a]", "a["),
		("^[[a]+$", "a[", "a]"),
		("^[a&&b]+$", "a&b", "c"),
		("^[a||b]+$", "a|b", "c"),
		("^[\\w-]+$", "a-1_", "a.b"),
		("^[^\\W\\d]+$", "ab_", "a1"),
		("^[+--]+$", "+,-", "."),
		("a++b", "aab", "a"),
		("^(?:a|ab){2}+c", "aac", "abac"),
		("^(?:a?){2}+b", "aab", "aaab"),
		("^(a|ab)?+c", "ac", "abc"),
		("^(?:a(b){2}+)++$", "abbabb", "abba"),
		("^[ab]{1,2}+b$", "aab", "ab"),
		("(?a)^\\w+$", "a", "\u{e9}"),
	] {
		assert!(found(regex, hit), "{regex} {hit:?}");
		assert!(!found(regex, miss), "{regex} {miss:?}");
	}
}

#[test]
fn line_end_and_letters_outside_of_ascii_count_as_in_python() {
	for (regex, path, wanted) in [
		("a$", "a\n", true),
		("a$", "a\n\n", false),
		("a\\Z", "a\n", false),
		("a\\Z", "a", true),
		("a.b", "a\nb", false),
		("^\\w$", "\u{e9}", true),
		("^\\w+$", "e\u{301}", false),
		("e\\b", "e\u{301}", true),
		("e\\B", "e\u{301}", false),
		("^\\d$", "\u{661}", true),
		("^\\d$", "\u{bd}", false),
		("\\s", "a\u{a0}b", true),
		("\\s", "a\u{1c}b", true),
		("(?a)\\s", "a\u{1c}b", false),
		("(?a)\\d", "\u{661}", false),
		("(?a:a)(?i:\\w)", "a\u{17f}", true),
		("(?i)\u{c9}", "\u{e9}", true),
	] {
		assert_eq!(found(regex, path), wanted, "{regex} {path:?}");
	}
}

#[test]
fn byte_that_is_no_letter_is_1_sign() {
	let path = Path::new(OsStr::from_bytes(b"caf\xe9\xff.py"));
	for (regex, wanted) in [
		("^caf..\\.py$", true),
		("^caf.\\.py$", false),
		("^caf[^/]+$", true),
		("^caf\\w", false),
	] {
		let found = PathRegex::read(regex).unwrap().finds(path);
		assert_eq!(found, Some(wanted), "{regex}");
	}
}

#[test]
fn regex_python_refuses_is_refused() {
	for (regex, cause) in [
		("(a", "'(' that is not closed"),
		("a)", "')' without its '('"),
		("[a", "'[' that is not closed"),
		("[b-a]", "ends before it starts"),
		("[\\w-a]", "ends before it starts"),
		("*a", "repeats nothing"),
		("^*", "repeats nothing"),
		("a**", "twice in a row"),
		("a{3,2}", "ends before it starts"),
		("a\\", "ends with a single"),
		("\\p{L}", "'\\p'"),
		("\\x4", "'\\x4'"),
		("\\ud800", "'\\ud800'"),
		("\\1", "names a group"),
		("(?P=n)", "names a group"),
		("(?P<n>a)(?P<n>b)", "2 groups 'n'"),
		("a(?i)b", "behind its start"),
		("(?<n>a)", "'(?P<name>..)'"),
		("(?R)", "unknown kind"),
		("(?ai)a", "'a' and 'i'"),
		("(?a)(?i:a)", "'a' and 'i'"),
		("(?i)b(?a:a)", "'a' and 'i'"),
	] {
		let found = PathRegex::read(regex).unwrap_err();
		assert!(found.contains(cause), "{regex}: {found}");
	}
}

#[test]
fn search_that_takes_too_long_is_given_up_and_told_with_its_first_path() {
	let regex = PathRegex::read("^(?!b)(a|aa|a.)+$(?<!a)")
		.unwrap()
		.at("check.toml:3");
	assert_eq!(regex.finds(Path::new("a")), Some(false));
	assert_eq!(regex.warning(), None);
	let long = format!("{letter}!!", letter = "a".repeat(80));
	assert_eq!(regex.finds(Path::new(&long)), None);
	assert_eq!(regex.finds(Path::new(&format!("c{long}"))), Some(false));
	assert_eq!(regex.finds(Path::new(&format!("a{long}"))), None);
	assert_eq!(regex.finds(Path::new(&long)), None);
	assert_eq!(
		regex.warning().unwrap(),
		format!(
			"check.toml:3: regex takes too long on '{long}': such a file is judged and never repaired, write the regex simpler"
		)
	);
}

#[test]
fn regex_that_gave_up_often_searches_less_and_still_decides_what_is_easy() {
	let read = || PathRegex::read("/(a|aa|a.)+$(?<!a)").unwrap();
	let path = |folder: usize, count: usize| {
		PathBuf::from(format!("{folder}/{hard}!!", hard = "a".repeat(count)))
	};
	let (fresh, tired) = (read(), read());
	for folder in 0..10 {
		assert_eq!(tired.finds(&path(folder, 40)), None);
	}
	assert_eq!(tired.finds(Path::new("d/ab")), Some(true));
	assert_eq!(tired.finds(Path::new("d/b")), Some(false));
	assert!((8..30).step_by(2).any(|count| {
		let middle = path(0, count);
		fresh.finds(&middle) == Some(false) && tired.finds(&middle).is_none()
	}));
}
