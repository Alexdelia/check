use std::slice;
use std::sync::Arc;

use capture::{Captured, LocalFuture};
use futures::future::join_all;

use crate::command_line::template_of;
use crate::judged_file::JudgedFile;
use crate::list_format::is_left_out;
use crate::stdin_answer::tell_answer;
use crate::too_old::{is_too_old, tell_too_old};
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

fn captured<'run>(
	run: &'run ToolRun<'run>,
	template: &'run [String],
	file: &'run Arc<JudgedFile>,
) -> LocalFuture<'run, Option<Captured>> {
	Box::pin(async move {
		let permit = run.permit().await?;
		let root = run.request().root;
		let call = tool_call(template, root, &file.folder, slice::from_ref(file))
			.with_stdin(file.content.clone());
		run.captured(template, call, permit).await
	})
}

fn judge_file<'run>(run: &'run ToolRun<'run>, file: Arc<JudgedFile>) -> LocalFuture<'run, ()> {
	Box::pin(async move {
		let template = template_of(run.request().format, &file.path);
		let Some(ended) = captured(run, template, &file).await else {
			return;
		};
		if ended.passed() && ended.stdout == file.content {
			run.pass(&file.path);
		} else {
			match is_left_out(run, &file).await {
				None => return,
				Some(true) => run.pass(&file.path),
				Some(false) if is_too_old(run.request().format, &ended) => {
					tell_too_old(run, template, &file).await;
				}
				Some(false) => tell_answer(run, template, &file, ended),
			}
		}
		run.progress();
	})
}
