use std::path::PathBuf;

use crate::unheld_use::unheld_warning;

#[test]
fn first_file_is_named_and_the_others_are_counted() {
	assert_eq!(unheld_warning("mypy", &[]), None);
	let list = ["src/app/lib/x.py", "a", "b"].map(PathBuf::from);
	let found = unheld_warning("mypy", &list).unwrap();
	assert_eq!(
		found.message,
		"src/app/lib/x.py is ignored by git, the commit does not hold it +2"
	);
	assert_eq!(
		found.help.unwrap(),
		"git check-ignore --verbose src/app/lib/x.py names the line that hides it; made on each machine: [check.mypy] input = [\"src/app/lib/x.py\"]"
	);
	let single = unheld_warning("mypy", &list[..1]).unwrap();
	assert!(single.message.ends_with("does not hold it"));
}
