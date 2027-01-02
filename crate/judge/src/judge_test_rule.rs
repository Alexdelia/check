use std::path::Path;

use capture::LocalFuture;
use finding::Finding;
use rust::{CoverageFloor, EndedTest, TestProgress, TestRequest, run_test};
use setting::{CoverageRule, cargo_code};
use verdict::{Failure, JudgeProgress, Judgment, NamedEnd, UnitEnd};

use crate::breakage::broken;
use crate::guarded_memory::GuardedMemory;
use crate::manifest_argument::argument_list;
use crate::own_input::OwnInput;
use crate::{TestJudgment, TestRuleRequest};

pub fn judge_test<'run>(request: &'run TestRuleRequest<'run>) -> LocalFuture<'run, TestJudgment> {
	Box::pin(async move {
		let check = request.check;
		let argument_list = match argument_list(&request.rule.argument_list, &check.directory) {
			Ok(argument_list) => argument_list,
			Err(breakage) => return TestJudgment::broken(breakage, String::new()),
		};
		match OwnInput::read(check, request.root, request.tree).await {
			Ok(own_input) => judged(request, &argument_list, &own_input).await,
			Err(cause) => {
				let message = format!(
					"cannot read the input of {name}: {cause}",
					name = check.name
				);
				TestJudgment::broken(broken(message), String::new())
			}
		}
	})
}

pub fn judge_test_rule<'run>(request: &'run TestRuleRequest<'run>) -> LocalFuture<'run, Judgment> {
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
		kept: progress.kept,
		total: progress.total,
	}
}

fn judged<'run>(
	request: &'run TestRuleRequest<'run>,
	argument_list: &'run [String],
	own_input: &'run OwnInput,
) -> LocalFuture<'run, TestJudgment> {
	Box::pin(async move {
		let rule = request.rule;
		let config = rule.config.as_ref().map(|path| request.root.join(path));
		let input_rule = request.check.input.as_ref();
		let code = cargo_code();
		let input = |path: &Path| input_rule.is_none_or(|input| input.selects(path));
		let end = run_test(
			&TestRequest {
				argument_list,
				config: config.as_deref(),
				coverage: rule.coverage.map(floor),
				document: &|path| !code.selects(path),
				ended: &|test| (request.settled)(UnitEnd::Named(named_end(test))),
				env_list: request.env_list,
				environment: request.environment,
				force: request.force,
				identity: own_input.identity(&request.identity),
				input: &input,
				is_stopped: request.is_stopped,
				outside_list: &rule.outside_list,
				profile: rule.profile.as_deref(),
				root: request.root,
				runner: request.runner,
				scratch: request.scratch,
				slot: request.slot,
				target_dir: request.target_dir,
				tree: request.tree,
			},
			request.step,
			&GuardedMemory::new(request.memory, own_input),
			&|progress| (request.progress)(judge_progress(progress)),
		)
		.await;
		TestJudgment::of(end)
	})
}

fn named_end(test: EndedTest) -> NamedEnd {
	let failure = test.has_failed.then(|| Failure {
		finding_list: vec![Finding::error(format!("{name} failed", name = test.name))],
		..Failure::default()
	});
	NamedEnd {
		duration: test.duration,
		failure,
		is_retried: test.is_retried,
		name: test.name,
	}
}
