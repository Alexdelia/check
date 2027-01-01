use std::collections::VecDeque;

use capture::LocalFuture;
use futures::StreamExt as _;
use futures::stream::FuturesUnordered;
use verdict::Judgment;

use crate::CommandRequest;
use crate::argv::variant_argv_list;
use crate::judge_state::JudgeState;
use crate::target::{Target, subject_set, target_list};
use crate::tool_run::ToolRun;

pub fn judge_command<'run>(request: &'run CommandRequest<'run>) -> LocalFuture<'run, Judgment> {
	Box::pin(async move {
		let command = request.command;
		let argv_list = variant_argv_list(&command.argv, &command.variant_list);
		let tool = ToolRun::new(request);
		let mut state = JudgeState::new(request, &subject_set(request), argv_list.len());
		for argv in &argv_list {
			judge_variant(request, &tool, argv, &mut state).await;
			if state.is_over() {
				break;
			}
		}
		state.finish(tool.text())
	})
}

fn judge_variant<'call>(
	request: &'call CommandRequest<'call>,
	tool: &'call ToolRun<'call>,
	argv: &'call [String],
	state: &'call mut JudgeState<'_>,
) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let mut queue: VecDeque<Target> = target_list(request, argv).into();
		let mut running = FuturesUnordered::new();
		loop {
			while !tool.is_halted()
				&& !state.is_useless()
				&& running.len() < request.permit_count.max(1)
			{
				let Some(target) = queue.pop_front_if(|target| !state.is_waiting(target)) else {
					break;
				};
				if state.is_pointless(&target) {
					continue;
				}
				running.push(tool.run(argv, target));
			}
			let Some((target, end)) = running.next().await else {
				break;
			};
			let (probe_list, next_list): (Vec<Target>, Vec<Target>) = state
				.settle(target, end)
				.into_iter()
				.partition(|next| matches!(next, Target::Probe(_)));
			for probe in probe_list.into_iter().rev() {
				queue.push_front(probe);
			}
			queue.extend(next_list);
		}
	})
}
