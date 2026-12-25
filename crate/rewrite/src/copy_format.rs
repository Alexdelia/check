use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{Captured, LocalFuture, on_thread};
use futures::future::{join, join_all};
use tokio::sync::SemaphorePermit;

use crate::batch::{batch_list, halves, share};
use crate::command_line::{program, takes_one_file, template_of, with_file};
use crate::copy_folder::{CopyFolder, CopyRequest, Made, ReadCompanion};
use crate::difference::is_blank;
use crate::judged_file::{JudgedFile, flat};
use crate::tool_call::tool_call;
use crate::tool_run::ToolRun;
use crate::unread_encoding::unread_encoding;
use crate::{Companion, FormatRequest, Reader};

type FileList = Vec<Arc<JudgedFile>>;

#[derive(Debug)]
struct CopyJudge<'run> {
	companion_list: Arc<[ReadCompanion]>,
	run: &'run ToolRun<'run>,
}

#[derive(Clone, Copy, Debug)]
struct Group<'run> {
	folder: &'run Path,
	template: &'run [String],
}

#[derive(Debug)]
struct Attempt {
	captured: Captured,
	made_list: Vec<Made>,
}

impl CopyJudge<'_> {
	fn attempt<'call>(
		&'call self,
		group: Group<'call>,
		batch: &'call FileList,
		permit: SemaphorePermit<'call>,
	) -> LocalFuture<'call, Option<Attempt>> {
		Box::pin(async move {
			let request = self.copy_request(batch);
			let copy = self.unbroken(flat(on_thread(move || CopyFolder::fill(&request)).await))?;
			let call = tool_call(group.template, &copy.root(), group.folder, batch);
			let top = copy.top().to_path_buf();
			let ended = self.run.captured(group.template, call, permit).await;
			let file_list = batch.clone();
			let made_list = on_thread(move || copy.made(&file_list)).await;
			Some(Attempt {
				captured: readable(&ended?, &top),
				made_list: self.unbroken(made_list.map_err(|cause| unthreaded(&cause)))?,
			})
		})
	}

	fn compare(&self, group: Group<'_>, file: &JudgedFile, made: Made, words: &Captured) {
		let name = program(group.template);
		let path = file.path.display();
		match made {
			Made::Content(content) if is_blank(&content) && !is_blank(&file.content) => {
				self.run.break_with(format!("{name} emptied {path}"));
			}
			Made::Content(content) => {
				let refusal = unread_encoding(&content, words).filter(|_| content == file.content);
				match refusal {
					Some(refused) => self.run.fail(group.template, &file.path, &refused),
					None => self.run.compare(file, content),
				}
			}
			Made::Nothing => self.run.break_with(format!("{name} removed {path}")),
			Made::Unreadable(cause) => self
				.run
				.break_with(format!("cannot read what {name} made of {path}: {cause}")),
		}
	}

	fn copy_request(&self, batch: &FileList) -> CopyRequest {
		let request = self.run.request();
		CopyRequest {
			companion_list: Arc::clone(&self.companion_list),
			file_list: batch.clone(),
			root: request.root.to_path_buf(),
			scratch: request.scratch.to_path_buf(),
		}
	}

	fn judge<'call>(&'call self, group: Group<'call>, batch: FileList) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let Some(permit) = self.run.permit().await else {
				return;
			};
			let Some(attempt) = self.attempt(group, &batch, permit).await else {
				return;
			};
			if attempt.captured.passed() {
				for (file, made) in batch.iter().zip(attempt.made_list) {
					self.compare(group, file, made, &attempt.captured);
				}
			} else if let [file] = batch.as_slice() {
				self.run.fail(group.template, &file.path, &attempt.captured);
			} else {
				let (first, second) = halves(batch);
				let ((), ()) = join(self.judge(group, first), self.judge(group, second)).await;
			}
			self.run.progress();
		})
	}

	fn unbroken<T>(&self, answer: Result<T, String>) -> Option<T> {
		answer.map_err(|message| self.run.break_with(message)).ok()
	}
}

pub(crate) fn judge_copy<'run>(
	run: &'run ToolRun<'run>,
	file_list: FileList,
) -> LocalFuture<'run, ()> {
	Box::pin(async move {
		if file_list.is_empty() {
			return;
		}
		let companion_list = match read_companion_list(run.request()).await {
			Ok(companion_list) => Arc::from(companion_list),
			Err(message) => {
				run.break_with(message);
				return;
			}
		};
		let limit = share(file_list.len(), run.request().permit_count);
		let group_map = group_map(run.request(), file_list);
		let judge = CopyJudge {
			companion_list,
			run,
		};
		let judge_list = group_map
			.iter()
			.flat_map(|((folder, template), group_list)| {
				let group_limit = if takes_one_file(template) { 1 } else { limit };
				batch_list(group_list.clone(), group_limit, |file| {
					file.path.as_os_str().len()
				})
				.into_iter()
				.map(|batch| judge.judge(Group { folder, template }, batch))
				.collect::<Vec<_>>()
			});
		drop(join_all(judge_list).await);
	})
}

fn group_map(
	request: &FormatRequest<'_>,
	file_list: FileList,
) -> BTreeMap<(PathBuf, Vec<String>), FileList> {
	let mut group_map: BTreeMap<(PathBuf, Vec<String>), FileList> = BTreeMap::new();
	for file in file_list {
		let template = with_file(template_of(request.format, &file.path));
		group_map
			.entry((file.folder.clone(), template))
			.or_default()
			.push(file);
	}
	group_map
}

fn read_companion(reader: &Reader, companion: Companion) -> Result<Option<ReadCompanion>, String> {
	reader(&companion.path)
		.map_err(|cause| {
			format!(
				"cannot read {path}: {cause}",
				path = companion.path.display()
			)
		})
		.map(|read| read.map(|content| ReadCompanion { companion, content }))
}

fn read_companion_list<'run>(
	request: &'run FormatRequest<'run>,
) -> LocalFuture<'run, Result<Vec<ReadCompanion>, String>> {
	let companion_list = request.companion_list.to_vec();
	let reader = Arc::clone(request.reader);
	Box::pin(async move {
		flat(
			on_thread(move || {
				companion_list
					.into_iter()
					.filter_map(|companion| read_companion(&reader, companion).transpose())
					.collect()
			})
			.await,
		)
	})
}

fn readable(captured: &Captured, top: &Path) -> Captured {
	let shown = |words: &[u8]| {
		String::from_utf8_lossy(words)
			.replace(&*top.to_string_lossy(), "")
			.into_bytes()
	};
	Captured {
		code: captured.code,
		stderr: shown(&captured.stderr),
		stdout: shown(&captured.stdout),
	}
}

fn unthreaded(cause: &io::Error) -> String {
	format!("cannot work on a thread: {cause}")
}
