use crate::test_support::answer::{exit, printed};
use crate::test_support::format_case::{FormatCase, broken_message, failed_list, file_list};
use crate::test_support::project::Project;
use crate::test_support::scripted_step::ScriptedStep;

#[test]
fn blank_output_of_a_tool_that_ignores_so_leaves_the_file() {
	let project = Project::new(&[("a.sh", "a\n"), ("blank.sh", "\n\n")]);
	let mut case = FormatCase::stdin(&["shfmt", "-"]);
	case.format.answer.blank_is_ignored = true;
	let silent = ScriptedStep::new(|_| printed(""));
	let refused = ScriptedStep::new(|_| exit(1, ""));

	let ignored = case.judge(&project, &silent, &["a.sh", "blank.sh"]);

	assert_eq!(
		ignored.judgment.passed_list,
		file_list(&["a.sh", "blank.sh"])
	);
	assert_eq!(ignored.change_list, []);
	assert_eq!(
		failed_list(&case.judge(&project, &refused, &["a.sh"])),
		["a.sh: exit code 1"]
	);
}

#[test]
fn name_printed_in_place_of_the_content_is_never_written() {
	let project = Project::new(&[("sub/a.sh", "a  b\n"), ("sub/b.sh", "sub/b.sh  \n")]);
	let case = FormatCase::stdin(&["shfmt", "-l", "-"]);
	let listing = ScriptedStep::new(|_| printed("sub/a.sh\n"));
	let cut = ScriptedStep::new(|_| printed("sub/b.sh\n"));

	let named = case.judge(&project, &listing, &["sub/a.sh"]);

	assert_eq!(named.change_list, []);
	assert_eq!(
		broken_message(&named),
		"shfmt printed the name of sub/a.sh, not its content: take the option that lists files out of 'argument'"
	);
	assert_eq!(
		case.judge(&project, &cut, &["sub/b.sh"]).change_list.len(),
		1
	);
}
