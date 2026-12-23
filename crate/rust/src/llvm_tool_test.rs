use std::fs;
use std::path::Path;

use crate::llvm_tool::LlvmTool;
use crate::test_support::{Project, broken_message};

fn missing(project: &Project) -> String {
	broken_message(
		*project
			.with_request(|request| LlvmTool::find(request, None))
			.unwrap_err(),
	)
}

#[test]
fn variable_wins_then_the_toolchain_then_path() {
	let mut project = Project::new().covered();
	project.write("tool/llvm-cov", "");
	project.write("tool/llvm-profdata", "");
	let library = project.path("toolchain/lib");
	let find = |asked: &Project, directory: Option<&Path>| {
		asked
			.with_request(|request| LlvmTool::find(request, directory))
			.unwrap()
	};
	assert_eq!(
		find(&project, Some(&library)),
		LlvmTool {
			cov: project.path("toolchain/bin/llvm-cov"),
			profdata: project.path("toolchain/bin/llvm-profdata"),
		}
	);
	assert_eq!(
		find(&project, Some(Path::new("/no/lib"))),
		LlvmTool {
			cov: project.path("tool/llvm-cov"),
			profdata: project.path("tool/llvm-profdata"),
		}
	);
	project
		.env_list
		.push(("LLVM_COV".into(), "/own/cov".into()));
	project
		.env_list
		.push(("LLVM_PROFDATA".into(), "/own/profdata".into()));
	assert_eq!(
		find(&project, Some(&library)),
		LlvmTool {
			cov: "/own/cov".into(),
			profdata: "/own/profdata".into(),
		}
	);
}

#[test]
fn missing_tool_says_how_to_get_it() {
	let project = Project::new();
	assert_eq!(
		missing(&project),
		"cannot find llvm-cov; add the llvm-tools component to the toolchain, or set LLVM_COV and LLVM_PROFDATA"
	);
	project.write("tool/llvm-cov", "");
	assert!(missing(&project).starts_with("cannot find llvm-profdata; "));
}

#[test]
fn missing_tool_ends_the_run_before_the_tests() {
	let project = Project::new().covered();
	fs::remove_file(project.path("toolchain/bin/llvm-cov")).unwrap();
	let step = project.tool_step(|_, _| None);
	assert!(broken_message(project.run(&step)).starts_with("cannot find llvm-cov; "));
	assert_eq!(step.argument_list().len(), 2);
}
