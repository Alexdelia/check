use capture::LocalFuture;
use finding::Parser;
use setting::{CommandGroup, FileArgument, ToolCommand};
use verdict::{JudgeEnd, JudgeProgress, Judgment};

use crate::CommandRequest;
use crate::answer::CallEnd;
use crate::call_line::CallLine;
use crate::tally::wide;
use crate::target::{Target, target_list};
use crate::tool_run::ToolRun;

pub fn repair_command<'run>(request: &'run CommandRequest<'run>) -> LocalFuture<'run, Judgment> {
	Box::pin(async move {
		let Some(command) = repairing(request.command) else {
			return Judgment::without_unit(JudgeEnd::Judged, String::new());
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
		let line_list = CallLine::list_of(request.command);
		let work_list: Vec<(&CallLine, Target)> = line_list
			.iter()
			.flat_map(|line| {
				target_list(request, line)
					.into_iter()
					.map(move |target| (line, target))
			})
			.collect();
		let total = work_list.iter().map(|work| unit_count(&work.1)).sum();
		let tool = ToolRun::new(request);
		let mut done = 0_u64;
		let mut end = JudgeEnd::Judged;
		for (line, target) in work_list {
			let size = unit_count(&target);
			if let Some(Ok(halt)) = tool.run(line, target).await.1.map(CallEnd::halt) {
				end = halt;
				break;
			}
			done = done.saturating_add(size);
			(request.progress)(JudgeProgress {
				done,
				failed: 0,
				kept: done,
				total,
			});
		}
		Judgment::without_unit(end, tool.text())
	})
}

fn repairing(command: &ToolCommand) -> Option<ToolCommand> {
	Some(ToolCommand {
		argv: command.fix.clone()?,
		argv_group_list: command
			.argv_group_list
			.iter()
			.filter_map(|group| {
				Some(CommandGroup {
					argv: group.fix.clone()?,
					..group.clone()
				})
			})
			.collect(),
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
