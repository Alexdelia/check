use std::fs;

use crate::gate::{FULL, HOOK, WHOLE, gated_project};

const HIDDEN_EDIT_THEN_TOUCH: &str = r#"
is_hidden=0
if [ -e "$top/hidden" ]; then
	is_hidden=1
	rm "$top/hidden"
	echo good >a.txt
fi
code=0
if grep --quiet bad a.txt; then code=1; fi
if [ "$is_hidden" = 1 ]; then echo bad >a.txt; fi
touch a.txt
exit "$code"
"#;
const WARNING: &str = "a.txt changed during the run, maybe by the check: result not stored";

#[test]
fn check_that_only_touches_its_input_never_hides_an_edit_of_somebody_else() {
	let project = gated_project(WHOLE, HIDDEN_EDIT_THEN_TOUCH);
	let shown = project.shown(&FULL);
	assert!(shown.contains(WARNING), "{shown}");
	assert!(shown.ends_with("exit Some(0)\n"), "{shown}");

	project.write("a.txt", "bad\n");
	fs::write(project.path("hidden"), "").unwrap();
	assert_eq!(project.code(&FULL), 1_i32);
	assert_eq!(project.code(&FULL), 1_i32);
}

#[test]
fn check_that_touches_its_input_is_stored_from_its_own_copy_of_the_files() {
	let project = gated_project(WHOLE, HIDDEN_EDIT_THEN_TOUCH);
	project.write("a.txt", "b\n");
	project.git(&["add", "a.txt"]);
	project.write("a.txt", "c\n");

	assert_eq!(project.code(&HOOK), 0_i32);
	let count = project.line_count("gated.log");
	assert_eq!(project.code(&HOOK), 0_i32);
	assert_eq!(project.line_count("gated.log"), count);
}
