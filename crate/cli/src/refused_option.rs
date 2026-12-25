use ui::prose;
use ui::resource::hinted_command;

use crate::failure::Failure;
use crate::run_argument::RunArgument;

pub(crate) fn refused_option(run: &RunArgument) -> Option<Failure> {
	if run.refused.all {
		return Some(
			Failure::usage("--all is not an option of a run").with_help(prose!(
				"every file: {}; every finding of the last run: {}",
				hinted_command(&["check", "--full"]),
				hinted_command(&["check", "report", "--all"])
			)),
		);
	}
	if run.refused.no_cache {
		return Some(
			Failure::usage("--no-cache is not an option").with_help(prose!(
				"{} runs again, the result is still stored",
				hinted_command(&["--force"])
			)),
		);
	}
	let other_target = if run.target.staged {
		Some("--staged")
	} else {
		run.target.commit.is_some().then_some("--commit")
	};
	if let Some(flag) = other_target.filter(|_| run.action.fix) {
		return Some(
			Failure::usage(format!("--fix cannot be used with {flag}")).with_help(prose!(
				"{} repairs the worktree: leave out {}",
				hinted_command(&["--fix"]),
				hinted_command(&[flag])
			)),
		);
	}
	run.selection
		.name_list
		.iter()
		.find(|name| run.selection.skip_list.contains(name))
		.map(|name| Failure::usage(format!("'{name}' is both asked and skipped")))
}
