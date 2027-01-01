use crate::test_support::guessed_in;

const PATH_LIST: &[&str] = &[
	"Makefile",
	"one/src/util.rs",
	"src/lib.rs",
	"tool/Makefile",
	"tool/src/lib.rs",
	"two/src/util.rs",
];

fn read(text: &str) -> Vec<String> {
	guessed_in(PATH_LIST, text)
}

#[test]
fn path_of_a_part_of_the_project_is_its_own_file() {
	assert_eq!(
		read(concat!(
			"    Checking tool v0.1.0 (/repo/tool)\n",
			"error[E0425]: cannot find value\n",
			" --> src/lib.rs:3:5\n",
		)),
		[concat!(
			"error tool/src/lib.rs:3:5 cannot find value [E0425]\n",
			"or src/lib.rs, the output does not tell which"
		)]
	);
	assert_eq!(
		read(concat!(
			"make[1]: Entering directory '/repo/tool'\n",
			"src/lib.rs:4:1: error: odd thing here\n",
			"make[1]: Leaving directory '/repo/tool'\n",
			"src/lib.rs:5:1: error: odd thing here\n",
		)),
		[
			"error tool/src/lib.rs:4:1 odd thing here [-]",
			"error src/lib.rs:5:1 odd thing here [-]",
		]
	);
}

#[test]
fn path_that_may_be_two_files_names_both() {
	assert_eq!(
		read("src/lib.rs:3:5: error: odd thing here\n"),
		[
			"error src/lib.rs:3:5 odd thing here [-]\nor tool/src/lib.rs, the output does not tell which"
		]
	);
	assert_eq!(
		read("/repo/src/lib.rs:3:5: error: odd thing here\n"),
		["error src/lib.rs:3:5 odd thing here [-]"]
	);
}

#[test]
fn stored_warning_of_the_root_stays_at_the_root() {
	assert_eq!(
		read(concat!(
			"warning: unused variable: `unread`\n",
			" --> src/lib.rs:2:9\n",
			"\n",
			"    Checking tool v0.1.0 (/repo/tool)\n",
			"error[E0425]: cannot find value `y` in this scope\n",
			" --> tool/src/lib.rs:2:17\n",
		)),
		[
			"warning src/lib.rs:2:9 unused variable: `unread` [-]",
			"error tool/src/lib.rs:2:17 cannot find value `y` in this scope [E0425]",
		]
	);
}
