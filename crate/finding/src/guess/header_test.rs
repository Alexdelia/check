use crate::test_support::guessed_in;

const PATH_LIST: &[&str] = &[
	"doc/a.md",
	"src/a.py",
	"src/b.py",
	"t/a.sql",
	"t/index.html",
];

fn read(text: &str) -> Vec<String> {
	guessed_in(PATH_LIST, text)
}

#[test]
fn finding_belongs_to_the_file_above_it() {
	assert_eq!(
		read(concat!(
			"src/a.py:\n",
			"\t3: Wrong indentation type\n",
			"\tWrong line endings here\n",
			"doc/a.md:\n",
			"\t7: Trailing whitespace\n",
			"\n",
			"3 errors found\n",
		)),
		[
			"error src/a.py:3 Wrong indentation type [-]",
			"error src/a.py Wrong line endings here [-]",
			"error doc/a.md:7 Trailing whitespace [-]",
		]
	);
}

#[test]
fn code_before_the_place_is_the_code_of_the_finding() {
	assert_eq!(
		read("t/index.html\n--------\nH025 3:4 Tag seems to be an orphan. <b>\n"),
		["error t/index.html:3:4 Tag seems to be an orphan. <b> [H025]"]
	);
}

#[test]
fn table_with_a_wrapped_message_is_read() {
	assert_eq!(
		read(concat!(
			"== [t/a.sql] FAIL\n",
			"L:   1 | P:  10 | LT01 | Expected only single space before\n",
			"                       | naked identifier.\n",
			"L:   2 | P:   1 | CP01 | Keywords must be upper case.\n",
		)),
		[
			"error t/a.sql:1:10 Expected only single space before naked identifier [LT01]",
			"error t/a.sql:2:1 Keywords must be upper case [CP01]",
		]
	);
}

#[test]
fn time_of_a_test_runner_is_no_place_in_the_file_above_it() {
	assert_eq!(
		read(concat!(
			"00:00 +0: loading src/a.py\n",
			"00:12 +0 -2: Some tests failed.\n",
		)),
		[""; 0]
	);
}
