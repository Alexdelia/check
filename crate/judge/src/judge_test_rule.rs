use std::path::Path;

use capture::LocalFuture;
use rust::{CoverageFloor, TestProgress, TestRequest, run_test};
use setting::CoverageRule;
use verdict::{JudgeProgress, Judgment};

use crate::manifest_argument::argument_list;
use crate::{TestJudgment, TestRuleRequest};

#[must_use]
pub fn judge_test<'run>(
	request: &'run TestRuleRequest<'run>,
) -> LocalFuture<'run, TestJudgment> {
	Box::pin(async move {
		let rule = request.rule;
		let argument_list = match argument_list(&rule.argument_list, &request.check.directory) {
			Ok(argument_list) => argument_list,
			Err(breakage) => return TestJudgment::broken(breakage, String::new()),
		};
		let config = rule.config.as_ref().map(|path| request.root.join(path));
		let input = |path: &Path| {
			request
				.check
				.input
				.as_ref()
				.is_none_or(|rule| rule.selects(path))
		};
		let end = run_test(
			&TestRequest {
				argument_list: &argument_list,
				config: config.as_deref(),
				coverage: rule.coverage.map(floor),
				env_list: request.env_list,
				force: request.force,
				identity: request.identity,
				input: &input,
				profile: rule.profile.as_deref(),
				root: request.root,
				runner: request.runner,
				scratch: request.scratch,
				slot: request.slot,
				target_dir: request.target_dir,
				tree: request.tree,
			},
			request.step,
			request.memory,
			&|progress| (request.progress)(judge_progress(progress)),
		)
		.await;
		TestJudgment::of(end)
	})
}

#[must_use]
pub fn judge_test_rule<'run>(
	request: &'run TestRuleRequest<'run>,
) -> LocalFuture<'run, Judgment> {
	Box::pin(async move { judge_test(request).await.judgment })
}

const fn floor(rule: CoverageRule) -> CoverageFloor {
	CoverageFloor {
		function: rule.function,
		line: rule.line,
		region: rule.region,
	}
}

const fn judge_progress(progress: TestProgress) -> JudgeProgress {
	JudgeProgress {
		done: progress.done,
		failed: progress.failed,
		total: progress.total,
	}
}
