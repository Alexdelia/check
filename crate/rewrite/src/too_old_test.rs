use setting::{FormatAnswer, TooOld, ToolFormat};
use verdict::JudgeEnd;

use crate::test_support::answer::{exit, printed};
use crate::test_support::format_case::{FormatCase, broken_message, failed_list, owned};
use crate::test_support::project::Project;
use crate::test_support::scripted_step::ScriptedStep;

const REFUSAL: &str = "flag provided but not defined: -apply-ignore\nusage: shfmt\n";

fn case() -> FormatCase {
	FormatCase::new(ToolFormat {
		answer: FormatAnswer {
			blank_is_ignored: true,
			too_old: Some(TooOld {
				needs: "3.8".to_owned(),
				pattern: "not defined: -apply-ignore".to_owned(),
			}),
		},
		argv: owned(&["shfmt", "--apply-ignore", "-"]),
		stdin: true,
		..ToolFormat::default()
	})
}

#[test]
fn program_that_does_not_know_the_option_is_told_with_its_version() {
	let project = Project::new(&[("a.sh", "a\n"), ("b.sh", "b\n")]);
	for (version, told) in [
		("v3.7.0\n", "shfmt 3.7.0"),
		("shfmt version 3.7.0\n", "shfmt 3.7.0"),
		("(devel)\n", "shfmt"),
	] {
		let step = ScriptedStep::new(|call| {
			if call.argv().iter().any(|word| *word == "--version") {
				printed(version)
			} else {
				exit(2, REFUSAL)
			}
		});

		let rewrite = case().judge(&project, &step, &["a.sh", "b.sh"]);

		assert_eq!(
			broken_message(&rewrite),
			format!("{told} is too old, 3.8 or newer is needed")
		);
		let JudgeEnd::Broken(breakage) = &rewrite.judgment.end else {
			panic!("{rewrite:?}");
		};
		assert_eq!(breakage.help.as_deref(), Some("install shfmt 3.8 or newer"));
		assert_eq!(rewrite.change_list, []);
		assert_eq!(rewrite.judgment.failed_list, []);
	}
}

#[test]
fn script_that_holds_the_words_is_no_old_program() {
	let project = Project::new(&[("a.sh", "echo not defined: -apply-ignore\n")]);
	let same = ScriptedStep::new(|call| printed(call.stdin().to_vec()));
	let refused = ScriptedStep::new(|_| exit(1, "a.sh:1:1: bad word\n"));

	assert!(case().judge(&project, &same, &["a.sh"]).judgment.passed());
	assert_eq!(
		failed_list(&case().judge(&project, &refused, &["a.sh"])),
		["a.sh:1:1: bad word"]
	);
}
