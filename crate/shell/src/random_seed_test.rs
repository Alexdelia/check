use std::ffi::{OsStr, OsString};

use crate::random_seed::without_random_seed;

#[test]
fn only_the_seed_of_the_shell_is_removed() {
	for (flag_text, kept) in [
		(" -frandom-seed=9570phqw0r", None),
		(" ", None),
		(
			" -frandom-seed=9570phqw0r -isystem /a  -O2",
			Some(" -isystem /a  -O2"),
		),
		(
			"-frandom-seed=project -frandom-seed=PROJECTSEE",
			Some("-frandom-seed=project -frandom-seed=PROJECTSEE"),
		),
	] {
		assert_eq!(
			without_random_seed(OsStr::new(flag_text)),
			kept.map(OsString::from),
			"{flag_text}"
		);
	}
}
