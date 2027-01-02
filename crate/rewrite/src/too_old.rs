use capture::{Call, Captured, LocalFuture};
use setting::ToolFormat;
use verdict::{Breakage, JudgeEnd};

use crate::command_line::program;
use crate::judged_file::JudgedFile;
use crate::tool_run::ToolRun;

const VERSION_OPTION: &str = "--version";

pub(crate) fn is_too_old(format: &ToolFormat, ended: &Captured) -> bool {
	!ended.passed()
		&& format.answer.too_old.as_ref().is_some_and(|rule| {
			!rule.pattern.is_empty()
				&& String::from_utf8_lossy(&ended.stderr).contains(&rule.pattern)
		})
}

pub(crate) fn tell_too_old<'run>(
	run: &'run ToolRun<'run>,
	template: &'run [String],
	file: &'run JudgedFile,
) -> LocalFuture<'run, ()> {
	Box::pin(async move {
		let name = program(template);
		let needs = run
			.request()
			.format
			.answer
			.too_old
			.as_ref()
			.map_or("", |rule| rule.needs.as_str());
		let asking = [name.to_owned(), VERSION_OPTION.to_owned()];
		let Some(permit) = run.permit().await else {
			return;
		};
		let call =
			Call::new(name, run.request().root.join(&file.folder)).argument_list([VERSION_OPTION]);
		let Some(ended) = run.captured(&asking, call, permit).await else {
			return;
		};
		let known =
			version(&ended).map_or_else(|| name.to_owned(), |found| format!("{name} {found}"));
		run.break_as(JudgeEnd::Broken(Breakage {
			help: Some(format!("install {name} {needs} or newer")),
			message: format!("{known} is too old, {needs} or newer is needed"),
			missing_program: None,
		}));
	})
}

fn version(ended: &Captured) -> Option<String> {
	String::from_utf8_lossy(&ended.stdout)
		.split_whitespace()
		.map(|word| word.trim_start_matches('v'))
		.find(|word| word.starts_with(|first: char| first.is_ascii_digit()))
		.map(ToOwned::to_owned)
}
