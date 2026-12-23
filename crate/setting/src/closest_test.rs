use crate::closest::{closest, distance, quoted_list, suggestion};

#[test]
fn distance_counts_edits() {
	assert_eq!(distance("", ""), 0);
	assert_eq!(distance("", "abc"), 3);
	assert_eq!(distance("abc", ""), 3);
	assert_eq!(distance("file", "file"), 0);
	assert_eq!(distance("files", "file"), 1);
	assert_eq!(distance("kitten", "sitting"), 3);
}

#[test]
fn closest_name_comes_first() {
	assert_eq!(
		closest("shelcheck", &["typos", "shfmt", "shellcheck"]),
		["shellcheck"]
	);
	assert_eq!(
		closest("tidi", &["tide", "tidy", "tidily"]),
		["tide", "tidy", "tidily"]
	);
	assert_eq!(closest("zzz", &["typos", "shfmt"]), [""; 0]);
}

#[test]
fn at_most_3_names() {
	assert_eq!(closest("ab", &["aa", "ac", "ad", "ae"]).len(), 3);
}

#[test]
fn start_of_a_name_is_enough() {
	assert_eq!(closest("rust", &["rustfmt", "typos"]), ["rustfmt"]);
	assert_eq!(closest("ru", &["rustfmt"]), [""; 0]);
}

#[test]
fn text() {
	assert_eq!(
		suggestion("tidi", &["tide", "tidy"]).unwrap(),
		"did you mean 'tide' or 'tidy'?"
	);
	assert_eq!(suggestion("zzz", &["tidy"]), None);
	assert_eq!(quoted_list(&["a", "b"]), "'a', 'b'");
}
