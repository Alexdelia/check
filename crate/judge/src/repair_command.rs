use capture::LocalFuture;
use finding::Parser;
use setting::{FileArgument, ToolCommand};
use verdict::{JudgeEnd, JudgeProgress, Judgment};

use crate::CommandRequest;
use crate::answer::CallEnd;
use crate::argv::variant_argv_list;
use crate::tally::wide;
use crate::target::{Target, target_list};
use crate::tool_run::ToolRun;

pub fn repair_command<'run>(request: &'run CommandRequest<'run>) -> LocalFuture<'run, Judgment> {
	Box::pin(async move {
		let Some(command) = repairing(request.command) else {
			return repaired(JudgeEnd::Judged, String::new());
		};
		repair(&CommandRequest {
			command: &command,
			..*request
		})
		.await
	})
}

fn repair<'run>(request: &'run CommandRequest<'run>) -> LocalFuture<'run, Judgment> {
	Box::pin(async move {
		let argv_list = variant_argv_list(&request.command.argv, &request.command.variant_list);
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
		repaired(end, tool.text())
	})
}

const fn repaired(end: JudgeEnd, text: String) -> Judgment {
	Judgment {
		end,
		failed_list: Vec::new(),
		note: None,
		passed_list: Vec::new(),
		remark_list: Vec::new(),
		text,
	}
}

fn repairing(command: &ToolCommand) -> Option<ToolCommand> {
	Some(ToolCommand {
		argv: command.fix.clone()?,
		file_argument: match command.file_argument {
			FileArgument::Append | FileArgument::Folder => FileArgument::Append,
			FileArgument::Placeholder => FileArgument::Placeholder,
			FileArgument::Unused => FileArgument::Unused,
		},
		parser: Parser::Raw,
		rewritten_name_list: Vec::new(),
		..command.clone()
	})
}

fn unit_count(target: &Target) -> u64 {
	match target {
		Target::Directory(_) | Target::Probe(_) | Target::Project => 1,
		Target::FileList(file_list) => wide(file_list.len()),
	}
}
