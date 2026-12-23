use finding::{Finding, Parsed, ToolOutput};

use crate::preset::test_support::Request;

const HADOLINT_CONFIG_ERROR: &str = concat!(
	r#""Error parsing your config file in  '/work/dx/.hadolint.yaml':\n"#,
	r"It should contain one of the keys 'override', 'ignored'\nor 'trustedRegistries'. ",
	r"For example:\n\nignored:\n\t- DL3000\n\t- SC1099\n\n\n",
	r#"trustedRegistries:\n\t- docker.io\n\nexpected !!seq instead of !!str\n""#,
);

fn parsed(name: &str, stdout: &str, stderr: &str) -> Parsed {
	Request::default().command(name).parser.parse(ToolOutput {
		stderr: stderr.as_bytes(),
		stdout: stdout.as_bytes(),
	})
}

fn shown(name: &str, stdout: &str, stderr: &str) -> String {
	parsed(name, stdout, stderr)
		.finding_list
		.iter()
		.map(row)
		.collect()
}

fn row(finding: &Finding) -> String {
	format!(
		"{place}: {message} {code:?} {severity:?}\n",
		place = finding.place(),
		message = finding.message,
		code = finding.code,
		severity = finding.severity
	)
}

#[test]
fn container_lint_is_read_with_its_place_and_rule() {
	let stdout = concat!(
		"app/Dockerfile:1 DL3006 warning: Always tag the version of an image explicitly\n",
		"app/Dockerfile:2 SC2164 warning: Use 'cd ... || exit' in case cd fails.\n",
		"app/Dockerfile:3 DL4000 error: MAINTAINER is deprecated\n",
		"app/Dockerfile:4 DL3059 info: Multiple consecutive `RUN` instructions\n",
		"web.Dockerfile:4:1 unexpected 'F' expecting '#', '\\', ADD, or end of input \n",
	);

	insta::assert_snapshot!(shown("hadolint", stdout, ""), @r#"
	app/Dockerfile:1: Always tag the version of an image explicitly Some("DL3006") Warning
	app/Dockerfile:2: Use 'cd ... || exit' in case cd fails Some("SC2164") Warning
	app/Dockerfile:3: MAINTAINER is deprecated Some("DL4000") Error
	app/Dockerfile:4: Multiple consecutive `RUN` instructions Some("DL3059") Info
	web.Dockerfile:4:1: unexpected 'F' expecting '#', '\', ADD, or end of input None Error
	"#);
}

#[test]
fn container_lint_with_a_broken_configuration_is_an_error() {
	insta::assert_snapshot!(shown("hadolint", "", HADOLINT_CONFIG_ERROR), @"
	/work/dx/.hadolint.yaml: expected !!seq instead of !!str None Error
	");
	assert!(Request::default().command("hadolint").warning_fails);
}

#[test]
fn container_lint_that_crashed_has_no_finding() {
	let stderr = concat!(
		"hadolint: Uncaught exception ghc-internal:GHC.Internal.IO.Exception.IOException:\n\n",
		"absent.Dockerfile: withBinaryFile: does not exist (No such file or directory)\n\n",
		"HasCallStack backtrace:\n",
		"  ioError, called at src/GHC/Internal/Foreign/C/Error.hs:291:5 in ghc-internal\n",
	);

	assert_eq!(parsed("hadolint", "", stderr).finding_list, []);
}

#[test]
fn failed_documentation_example_is_read_with_its_cause() {
	let stdout = concat!(
		"running 5 tests\n",
		"test src/lib.rs - two (line 5) ... FAILED\n",
		"test src/lib.rs - one (line 1) - compile ... FAILED\n",
		"test src/lib.rs - three (line 9) ... ok\n",
		"test src/lib.rs - four (line 12) - compile fail ... ok\n",
		"test src/lib.rs - five (line 15) ... ignored\n",
		"error[E0425]: cannot find value `missing` in this scope\n",
		"error: aborting due to 1 previous error\n",
		"test result: FAILED. 2 passed; 2 failed; 1 ignored\n",
	);
	let stderr = "error: doctest failed, to rerun pass `--doc`\nerror: 1 target failed:\n";

	insta::assert_snapshot!(shown("doctest", stdout, stderr), @r#"
	src/lib.rs:5: two (line 5) ... FAILED None Error
	src/lib.rs:1: one (line 1) - compile ... FAILED None Error
	: cannot find value `missing` in this scope Some("E0425") Error
	"#);
}

#[test]
fn documentation_that_cannot_be_tested_says_why() {
	let stderr = concat!(
		"error: no library targets found in package `app`\n",
		"error: unclosed table, expected `]`\n",
		"error: current package believes it's in a workspace when it's not:\n",
		"error: package `app (a)` cannot be built\n",
		"error: could not compile `app` (lib) due to 1 previous error\n",
	);

	insta::assert_snapshot!(shown("doctest", "", stderr), @"
	: no library targets found in package `app` None Error
	: unclosed table, expected `]` None Error
	: current package believes it's in a workspace when it's not: None Error
	: package `app (a)` cannot be built None Error
	");
}

#[test]
fn nix_lint_that_judged_nothing_is_an_error() {
	let unreadable = "`a.nix` contains non-utf8 content\n";
	let config = concat!(
		"config error: unable to parse config file: TOML parse error at line 1, column 10\n",
		"  |\n1 | disabled=\"x\"\n  |          ^^^\n",
		"invalid type: string \"x\", expected a sequence\n\n",
	);

	assert_eq!(parsed("statix", unreadable, "").finding_list.len(), 1);
	assert_eq!(parsed("statix", "", config).finding_list.len(), 1);
	assert!(Request::default().command("statix").warning_fails);
}
