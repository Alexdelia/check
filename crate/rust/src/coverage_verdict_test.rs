use std::fs;
use std::path::PathBuf;

use capture::{Call, StepEnd};
use finding::Finding;

use crate::test_support::{AnswerStep, Project, call_variable, ran, test_end, test_log};
use crate::{CoverageCount, TestEnd};

fn export(root: &str, covered: u32) -> String {
	format!(
		r#"{{"data":[{{"files":[{{"filename":"{root}/crate/one/src/lib.rs"}}],"functions":[
		{{"filenames":["{root}/crate/one/src/lib.rs"],"regions":[[1,1,3,2,1,0,0,0],[2,2,2,8,{covered},0,0,0]]}}],
		"totals":{{"functions":{{"count":1,"covered":1}},"lines":{{"count":3,"covered":{line}}},"regions":{{"count":2,"covered":{region}}}}}}}]}}"#,
		line = covered.saturating_add(2),
		region = covered.saturating_add(1)
	)
}

fn write_raw(call: &Call) {
	let folder = PathBuf::from(call_variable(call, "CHECK_RUST_PROFILE_FOLDER").unwrap());
	for name in [
		"one-1/1.profraw",
		"one-1/other.txt",
		"run-1/1.profraw",
		"run-1/2.profraw",
	] {
		let path = folder.join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, "raw").unwrap();
	}
}

fn step(project: &Project, covered: u32) -> AnswerStep<'_> {
	let root = project.root().to_string_lossy().into_owned();
	project.tool_step(move |label, call| match label {
		"test" => {
			write_raw(call);
			None
		}
		"report coverage" => Some(ran(&export(&root, covered))),
		_ => None,
	})
}

fn command_list(step: &AnswerStep<'_>, project: &Project) -> Vec<String> {
	let root = project.root().to_string_lossy().into_owned();
	step.argument_list()
		.into_iter()
		.map(|argument_list| argument_list.join(" ").replace(&root, "ROOT"))
		.filter(|command| command.contains("llvm-"))
		.map(|command| {
			command
				.split(' ')
				.map(|part| {
					let name = part.rsplit('/').next().unwrap();
					if name.len() == 73 {
						"KEY.profdata"
					} else {
						part
					}
				})
				.collect::<Vec<_>>()
				.join(" ")
		})
		.collect()
}

#[test]
fn profiles_are_merged_per_binary_then_together() {
	let project = Project::new().covered();
	let run = step(&project, 1);
	let report = project.report(&run);
	assert!(report.passed, "{}", report.text);
	let coverage = report.coverage.unwrap();
	assert_eq!(
		coverage.line,
		CoverageCount {
			covered: 3,
			total: 3
		}
	);
	assert_eq!(report.finding_list, []);
	assert!(
		report
			.text
			.contains("coverage:\n  lines 100% (3/3), floor 100%\n")
	);
	let command_list = command_list(&run, &project);
	assert_eq!(command_list.len(), 4, "{command_list:#?}");
	let has = |part_list: &[&str]| {
		command_list
			.iter()
			.any(|command| part_list.iter().all(|part| command.contains(part)))
	};
	assert!(has(&["merge -sparse", "profile/one-1/1.profraw -o"]));
	assert!(has(&[
		"merge -sparse",
		"profile/run-1/1.profraw",
		"profile/run-1/2.profraw -o"
	]));
	assert!(has(&["merge -sparse", "-o ROOT/scratch/all.profdata"]));
	assert!(command_list[3].contains(
		"export -format=text -skip-expansions -summary-only -instr-profile=ROOT/scratch/all.profdata"
	));
	for name in ["one-1", "two-1", "run-1", "two"] {
		assert!(command_list[3].contains(&format!("-object ROOT/target/debug/{name} ")));
	}
	assert!(!has(&["other.txt"]));
}

#[test]
fn judged_coverage_needs_no_process_after_the_build() {
	let project = Project::new().covered();
	let first = project.report(&step(&project, 0));
	assert!(!first.passed);
	let again = step(&project, 1);
	let second = project.report(&again);
	assert_eq!(again.argument_list().len(), 1);
	assert_eq!(second.coverage, first.coverage);
	assert_eq!(second.finding_list, first.finding_list);
	assert!(!second.passed);
}

#[test]
fn coverage_of_a_project_that_moved_is_told_and_forgotten() {
	let project = Project::new().covered();
	let answer = step(&project, 0);
	let moving = project.tool_step(|label, call| {
		if label == "test" {
			project.write("crate/one/data.txt", "2");
		}
		Some(answer.answered(label, call))
	});
	let first = project.report(&moving);
	assert!(first.coverage.is_some());
	assert!(first.text.contains("nothing is stored"));
	project.write("crate/one/data.txt", "1");
	let second = project.report(&step(&project, 1));
	assert_eq!(second.binary_run, 3);
	assert!(second.passed);
}

#[test]
fn new_floor_or_new_mapping_is_judged_from_stored_profiles() {
	let mut project = Project::new().covered();
	drop(project.report(&step(&project, 0)));
	project.coverage.as_mut().unwrap().line = 60.0_f64;
	project.coverage.as_mut().unwrap().region = 50.0_f64;
	let lower = step(&project, 0);
	let report = project.report(&lower);
	assert!(report.passed);
	assert_eq!(report.binary_run, 0);
	assert_eq!(lower.argument_list().len(), 3);
	project.write_binary("one-1", "code", "new map");
	let changed = step(&project, 1);
	assert_eq!(project.report(&changed).binary_run, 0);
	assert_eq!(changed.argument_list().len(), 3);
}

#[test]
fn force_judges_coverage_again() {
	let mut project = Project::new().covered();
	drop(project.report(&step(&project, 0)));
	project.force = true;
	assert!(project.report(&step(&project, 1)).passed);
}

#[test]
fn below_the_floor_every_gap_and_the_totals_are_findings() {
	let project = Project::new().covered();
	let run = step(&project, 0);
	let report = project.report(&run);
	assert!(!report.passed);
	assert_eq!(
		report.finding_list,
		[
			Finding::error("not covered: `one` line 2")
				.at("crate/one/src/lib.rs")
				.line(2)
				.column(2),
			Finding::error("lines 66.66% (2/3), floor 100%; regions 50.00% (1/2), floor 100%"),
		]
	);
	assert!(report.text.contains(
		"  regions 50.00% (1/2), floor 100%\n  crate/one/src/lib.rs:2:2: not covered: `one` line 2\n"
	));
	assert_eq!(command_list(&run, &project).len(), 5);
}

#[test]
fn tests_that_start_nothing_instrumented_have_an_empty_profile() {
	let project = Project::new().covered();
	let root = project.root().to_string_lossy().into_owned();
	let run =
		project.tool_step(|label, _| (label == "report coverage").then(|| ran(&export(&root, 0))));
	assert!(!project.report(&run).passed);
	assert!(command_list(&run, &project)[0].contains(" -summary-only -empty-profile -object "));
	assert_eq!(project.memory.pass_count(), 3);
}

#[test]
fn failed_test_leaves_coverage_out_but_keeps_what_passed() {
	let project = Project::new().covered();
	let run = project.tool_step(|label, call| {
		(label == "test").then(|| {
			write_raw(call);
			test_end(
				100,
				&[
					test_log("one", "one", &[("ok", "")]),
					test_log("two", "run", &[("failed", "")]),
				],
			)
		})
	});
	let report = project.report(&run);
	assert_eq!(report.coverage, None);
	assert_eq!(command_list(&run, &project).len(), 1);
	assert_eq!(project.memory.pass_count(), 2);
}

#[test]
fn stored_profile_that_disappears_during_the_run_is_no_verdict() {
	let project = Project::new().covered();
	drop(project.report(&step(&project, 1)));
	project.write_binary("one-1", "new", "map");
	let run = project.tool_step(|label, _| {
		(label == "test").then(|| {
			project.memory.forget_profile();
			ran("")
		})
	});
	assert_eq!(
		project.run(&run),
		TestEnd::Broken {
			message: "the stored coverage of two::bin/two is gone, run again".to_owned(),
			text: String::new()
		}
	);
}

#[test]
fn full_disk_still_judges_the_coverage_of_this_run() {
	let project = Project::new().covered();
	project.memory.fill();
	let report = project.report(&step(&project, 1));
	assert!(report.passed);
	assert!(report.text.contains("cannot store a passed test binary"));
}

#[test]
fn merge_that_does_not_start_ends_the_run() {
	let project = Project::new().covered();
	let run = project.tool_step(|label, call| match label {
		"test" => {
			write_raw(call);
			None
		}
		"merge coverage" => Some(StepEnd::Stopped),
		_ => None,
	});
	assert_eq!(
		project.run(&run),
		TestEnd::Stopped(crate::UnfinishedTest::default())
	);
	assert_eq!(project.memory.pass_count(), 0);
}

#[test]
fn coverage_that_met_an_obstacle_of_the_memory_is_reported_again() {
	let project = Project::new().covered();
	project.memory.refuse("other packages");
	drop(project.report(&step(&project, 1)));
	let again = step(&project, 0);
	assert!(!project.report(&again).passed);
}
