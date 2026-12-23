use std::slice;
use std::sync::Arc;

use capture::{Captured, LocalFuture};
use futures::future::join_all;

use crate::command_line::{program, template_of};
use crate::difference::is_blank;
use crate::judged_file::JudgedFile;
use crate::tool_call::tool_call;
use crate::tool_run::ToolRun;

pub(crate) fn judge_stdin<'run>(
	run: &'run ToolRun<'run>,
	file_list: Vec<Arc<JudgedFile>>,
) -> LocalFuture<'run, ()> {
	Box::pin(async move {
		drop(join_all(file_list.into_iter().map(|file| judge_file(run, file))).await);
	})
}

fn judge_file<'run>(run: &'run ToolRun<'run>, file: Arc<JudgedFile>) -> LocalFuture<'run, ()> {
	Box::pin(async move {
		let template = template_of(run.request.format, &file.path);
		let ended = run
			.captured(template, || {
				tool_call(
					template,
					run.request.root,
					&file.folder,
					slice::from_ref(&file),
				)
				.with_stdin(file.content.clone())
			})
			.await;
		let Some(captured) = ended else {
			return;
		};
		if !captured.passed() {
			let words = Captured {
				stdout: Vec::new(),
				..captured
			};
			run.fail(template, &file.path, &words);
		} else if is_blank(&captured.stdout) && !is_blank(&file.content) {
			run.break_with(format!(
				"{program} printed nothing for {path}",
				path = file.path.display(),
				program = program(template),
			));
		} else {
			run.compare(&file, captured.stdout);
		}
		run.progress();
	})
}
