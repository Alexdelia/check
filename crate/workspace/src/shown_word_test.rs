use std::path::Path;

use crate::shown_word::shown_word;

#[test]
fn path_is_quoted_only_where_a_shell_needs_it() {
	for (path, shown) in [
		("dx/check.toml", "dx/check.toml"),
		("a b/check.toml", "'a b/check.toml'"),
		("it's", "'it'\\''s'"),
		("$x", "'$x'"),
		("", "''"),
	] {
		assert_eq!(shown_word(Path::new(path)), shown);
	}
}
