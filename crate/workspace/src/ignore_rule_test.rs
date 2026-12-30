use std::path::Path;

use crate::ignore_rule::names_the_file;

#[test]
fn only_a_pattern_with_the_name_of_the_file_means_it() {
	let path = Path::new("dx/check.toml");
	for (rule, is_meant) in [
		(".gitignore:1:check.toml\t./dx/check.toml", true),
		(".gitignore:1:/dx/check.toml\t./dx/check.toml", true),
		(".git/info/exclude:7:**/check.toml\t./dx/check.toml", true),
		("/home/a:b/ignore:3:check.toml\t./dx/check.toml", true),
		(".gitignore:1:*.toml\t./dx/check.toml", false),
		(".gitignore:1:dx/\t./dx/check.toml", false),
		(".gitignore:1:*\t./dx/check.toml", false),
		("", false),
	] {
		assert_eq!(names_the_file(rule, path), is_meant, "{rule}");
	}
}
