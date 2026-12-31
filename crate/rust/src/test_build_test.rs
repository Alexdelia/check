use finding::Finding;

use crate::TestEnd;
use crate::test_support::{Project, listing, ran, ran_with};

fn broken(message: &str, text: &str) -> TestEnd {
	TestEnd::Broken {
		message: message.to_owned(),
		text: text.to_owned(),
	}
}

fn failed_build(diagnostic: &str, code: i32) -> (TestEnd, Vec<Vec<String>>) {
	let mut project = Project::new();
	project.argument_list = vec!["--workspace".to_owned(), "--cargo-profile=fast".to_owned()];
	let step = project.tool_step(|label, call| {
		(label == "build").then(|| {
			if call.argv().contains(&"--no-run".as_ref()) {
				ran_with(code, diagnostic, "error: could not compile `one`\n")
			} else {
				ran_with(101, "", "warning: x\nerror: could not compile `one`\n")
			}
		})
	});
	let end = project.run(&step);
	let target = project.path("target").to_string_lossy().into_owned();
	let argument_list = step
		.argument_list()
		.into_iter()
		.map(|list| {
			list.into_iter()
				.map(|part| part.replace(&target, "TARGET"))
				.collect()
		})
		.collect();
	(end, argument_list)
}

#[test]
fn killed_build_is_no_verdict() {
	let project = Project::new();
	let step = project.tool_step(|label, call| {
		(label == "build").then(|| {
			if call.argv().contains(&"--no-run".as_ref()) {
				capture::StepEnd::Ran(capture::Captured {
					code: None,
					stderr: Vec::new(),
					stdout: Vec::new(),
				})
			} else {
				ran_with(101, "", "error: could not compile `one`\n")
			}
		})
	});
	assert_eq!(
		project.run(&step),
		broken("the build was killed", "error: could not compile `one`")
	);
}

#[test]
fn compiler_errors_are_findings() {
	let message = r#"{"reason":"compiler-message","package_id":"one-id","message":{"rendered":"error[E0425]: cannot find value `x`\n","level":"error","message":"cannot find value `x`","code":{"code":"E0425","explanation":null},"children":[],"spans":[{"file_name":"crate/one/src/lib.rs","line_start":2,"line_end":2,"column_start":5,"column_end":6,"is_primary":true,"label":null,"suggested_replacement":null,"expansion":null,"text":[]}]}}"#;
	let (end, argument_list) = failed_build(message, 101);
	let TestEnd::Judged(report) = end else {
		panic!("{end:?}");
	};
	assert!(!report.passed);
	assert_eq!(report.finding_list.len(), 1);
	let finding = &report.finding_list[0];
	assert_eq!(
		finding.path.as_deref(),
		Some("crate/one/src/lib.rs".as_ref())
	);
	assert_eq!((finding.line, finding.column), (Some(2), Some(5)));
	assert_eq!(finding.message, "cannot find value `x`");
	assert!(report.text.starts_with("the tests do not build\n\n"));
	assert_eq!(
		argument_list[2],
		[
			"cargo",
			"test",
			"--no-run",
			"--message-format",
			"json",
			"--locked",
			"--workspace",
			"--profile=fast",
			"--target-dir",
			"TARGET",
			"--config",
			"build.build-dir=\"TARGET\""
		]
	);
}

#[test]
fn build_failure_without_a_compiler_message_is_still_a_finding() {
	let end = failed_build("", 101).0;
	let TestEnd::Judged(report) = end else {
		panic!("{end:?}");
	};
	assert_eq!(
		report.finding_list,
		[Finding {
			is_machine: true,
			..Finding::error("could not compile `one`")
		}]
	);
}

#[test]
fn listing_that_fails_after_a_good_build_is_no_verdict() {
	assert_eq!(
		failed_build("", 0).0,
		broken(
			"the build passed but cargo nextest failed: error: could not compile `one`",
			"warning: x\nerror: could not compile `one`"
		)
	);
}

#[test]
fn missing_nextest_says_how_to_get_it() {
	let project = Project::new();
	let text = "error: no such command: `nextest`";
	let step = project.tool_step(|label, _| (label == "build").then(|| ran_with(101, "", text)));
	assert_eq!(
		project.run(&step),
		broken(
			"cannot start cargo-nextest: add cargo-nextest to the environment of the project",
			text
		)
	);
}

#[test]
fn unreadable_listing_is_no_verdict() {
	let project = Project::new();
	let step = project.tool_step(|label, _| (label == "build").then(|| ran("noise")));
	assert_eq!(
		project.run(&step),
		broken("cannot read the binary list of cargo nextest", "noise")
	);
}

#[test]
fn listing_builds_the_selection_with_the_granted_jobs() {
	let mut project = Project::new();
	project.config = Some("/dx/nextest.toml".into());
	project.profile = Some("coverage");
	let step = project.tool_step(|_, _| None);
	assert!(project.report(&step).passed);
	let target = project.path("target").to_string_lossy().into_owned();
	assert_eq!(
		step.argument_list()[1],
		[
			"cargo",
			"nextest",
			"list",
			"--list-type",
			"binaries-only",
			"--message-format",
			"json",
			"--cargo-message-format",
			"json-render-diagnostics",
			"--locked",
			"--user-config-file",
			"none",
			"--workspace",
			"--target-dir",
			&target,
			"--config",
			&format!("build.build-dir=\"{target}\""),
			"--config-file",
			"/dx/nextest.toml",
			"--profile",
			"coverage"
		]
	);
	for (name, value) in [
		("CARGO_BUILD_JOBS", Some("3")),
		("CARGO_PROFILE_DEV_DEBUG", Some("line-tables-only")),
		("CARGO_PROFILE_TEST_DEBUG", Some("line-tables-only")),
		("LLVM_PROFILE_FILE", None),
		("RUSTC_WRAPPER", None),
	] {
		assert_eq!(step.env(1, name).as_deref(), value, "{name}");
	}
}

#[test]
fn built_packages_are_named_and_noise_before_the_listing_is_skipped() {
	let project = Project::new();
	let sample = listing(&project.root());
	let step = project.tool_step(|label, _| {
		(label == "build").then(|| {
			ran_with(
				0,
				&format!("wrapper: hello\n{sample}"),
				"   Compiling two v0.1.0 (/w)\n   Compiling one v0.1.0\n    Finished `test`\n",
			)
		})
	});
	assert!(
		project
			.report(&step)
			.text
			.starts_with("built (2): one, two\n")
	);
	let fresh = project.report(&project.tool_step(|_, _| None));
	assert!(
		fresh
			.text
			.starts_with("built: nothing, every package was fresh\n")
	);
}
