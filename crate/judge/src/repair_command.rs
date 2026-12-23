use capture::LocalFuture;
use verdict::{JudgeEnd, JudgeProgress, Judgment};

use crate::CommandRequest;
use crate::answer::CallEnd;
use crate::argv::variant_argv_list;
use crate::tally::wide;
use crate::target::{Target, target_list};
use crate::tool_run::ToolRun;

#[must_use]
pub fn repair_command<'run>(request: &'run CommandRequest<'run>) -> LocalFuture<'run, Judgment> {
	Box::pin(async move {
		let command = request.command;
		let argv_list = command
			.fix
			.as_ref()
			.map(|fix| variant_argv_list(fix, &command.variant_list))
			.unwrap_or_default();
		let work_list: Vec<(&[String], Target)> = argv_list
			.iter()
			.flat_map(|argv| {
				target_list(request, argv)
					.into_iter()
					.map(|target| (argv.as_slice(), target))
			})
			.collect();
		let total = work_list.iter().map(|work| unit_count(&work.1)).sum();
		let tool = ToolRun::new(request);
		let mut done = 0_u64;
		let mut end = JudgeEnd::Judged;
		for (argv, target) in work_list {
			let size = unit_count(&target);
			if let Some(Ok(halt)) = tool.run(argv, target).await.1.map(CallEnd::halt) {
				end = halt;
				break;
			}
			done = done.saturating_add(size);
			(request.progress)(JudgeProgress {
				done,
				failed: 0,
				total,
			});
		}
		Judgment {
			end,
			failed_list: Vec::new(),
			note: None,
			passed_list: Vec::new(),
			text: tool.text(),
		}
	})
}

fn unit_count(target: &Target) -> u64 {
	match target {
		Target::Directory(_) | Target::Project => 1,
		Target::FileList(file_list) => wide(file_list.len()),
	}
}
