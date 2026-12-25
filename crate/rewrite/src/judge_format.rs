use capture::LocalFuture;

use crate::copy_format::judge_copy;
use crate::judged_file::judged_file_list;
use crate::list_format::judge_list;
use crate::stdin_format::judge_stdin;
use crate::tool_run::ToolRun;
use crate::{FormatRequest, Rewrite};

pub fn judge_format<'run>(request: &'run FormatRequest<'run>) -> LocalFuture<'run, Rewrite> {
	Box::pin(async move {
		let run = ToolRun::new(request);
		match judged_file_list(request).await {
			Ok(file_list) if request.format.stdin => {
				run.expect(file_list.len());
				let unproven_list = judge_list(&run, file_list).await;
				judge_stdin(&run, unproven_list).await;
			}
			Ok(file_list) => {
				run.expect(file_list.len());
				judge_copy(&run, file_list).await;
			}
			Err(message) => run.break_with(message),
		}
		run.finish()
	})
}
