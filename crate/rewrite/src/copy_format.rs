use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::Arc;

use capture::{Captured, LocalFuture, on_thread};
use futures::future::{join, join_all};

use crate::batch::{batch_list, halves, share};
use crate::command_line::{program, takes_one_file, template_of, with_file};
use crate::copy_folder::{CopyFolder, CopyRequest};
use crate::difference::is_blank;
use crate::judged_file::{JudgedFile, flat};
use crate::tool_call::tool_call;
use crate::tool_run::ToolRun;

type FileList = Vec<Arc<JudgedFile>>;

#[derive(Debug)]
struct CopyJudge<'run> {
	copy: Arc<CopyFolder>,
	run: &'run ToolRun<'run>,
}

#[derive(Clone, Copy, Debug)]
struct Group<'run> {
	folder: &'run PathBuf,
	template: &'run [String],
}

impl CopyJudge<'_> {
	fn compare<'call>(&'call self, group: Group<'call>, batch: FileList) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let copy = Arc::clone(&self.copy);
			let place_list: Vec<PathBuf> =
				batch.iter().map(|file| copy.place(&file.path)).collect();
			let read_list = on_thread(move || {
				place_list
					.iter()
					.map(fs::read)
					.collect::<Vec<io::Result<Vec<u8>>>>()
			})
			.await;
			match read_list {
				Ok(content_list) => {
					for (file, content) in batch.iter().zip(content_list) {
						self.compare_file(group, file, content);
					}
				}
				Err(cause) => self
					.run
					.break_with(format!("cannot work on a thread: {cause}")),
			}
		})
	}

	fn compare_file(&self, group: Group<'_>, file: &JudgedFile, copied: io::Result<Vec<u8>>) {
		let name = program(group.template);
		let path = file.path.display();
		match copied {
			Ok(content) if is_blank(&content) && !is_blank(&file.content) => {
				self.run.break_with(format!("{name} emptied {path}"));
			}
			Ok(content) => self.run.compare(file, content),
			Err(cause) if cause.kind() == ErrorKind::NotFound => {
				self.run.break_with(format!("{name} removed {path}"));
			}
			Err(cause) => self
				.run
				.break_with(format!("cannot read what {name} made of {path}: {cause}")),
		}
	}

	fn judge<'call>(&'call self, group: Group<'call>, batch: FileList) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let root = self.copy.root();
			let ended = self
				.run
				.captured(group.template, || {
					tool_call(group.template, &root, group.folder, &batch)
				})
				.await;
			let Some(captured) = ended else {
				return;
			};
			if captured.passed() {
				self.compare(group, batch).await;
				self.run.progress();
			} else if let [file] = batch.as_slice() {
				let words = Captured {
					code: captured.code,
					stderr: self.copy.readable(&captured.stderr),
					stdout: self.copy.readable(&captured.stdout),
				};
				self.run.fail(group.template, &file.path, &words);
				self.run.progress();
			} else {
				self.judge_halves(group, batch).await;
			}
		})
	}

	fn judge_halves<'call>(
		&'call self,
		group: Group<'call>,
		batch: FileList,
	) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let copy = Arc::clone(&self.copy);
			let restored_list = batch.clone();
			self.run.progress();
			match flat(on_thread(move || copy.restore(&restored_list)).await) {
				Ok(()) => {
					let (first, second) = halves(batch);
					let ((), ()) = join(self.judge(group, first), self.judge(group, second)).await;
				}
				Err(message) => self.run.break_with(message),
			}
		})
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
		let request = CopyRequest::new(run.request, &file_list);
		let copy = match flat(on_thread(move || CopyFolder::fill(&request)).await) {
			Ok(copy) => Arc::new(copy),
			Err(message) => {
				run.break_with(message);
				return;
			}
		};
		let limit = share(file_list.len(), run.request.permit_count);
		let group_map = group_map(run, file_list);
		let judge = CopyJudge {
			copy: Arc::clone(&copy),
			run,
		};
		let _: Vec<()> = join_all(
			group_map
				.iter()
				.flat_map(|((folder, template), group_list)| {
					let group_limit = if takes_one_file(template) { 1 } else { limit };
					batch_list(group_list.clone(), group_limit, |file| {
						file.path.as_os_str().len()
					})
					.into_iter()
					.map(|batch| judge.judge(Group { folder, template }, batch))
					.collect::<Vec<_>>()
				}),
		)
		.await;
		drop(judge);
		drop(on_thread(move || Arc::into_inner(copy).map(CopyFolder::discard)).await);
	})
}

fn group_map(run: &ToolRun<'_>, file_list: FileList) -> BTreeMap<(PathBuf, Vec<String>), FileList> {
	let mut group_map: BTreeMap<(PathBuf, Vec<String>), FileList> = BTreeMap::new();
	for file in file_list {
		let template = with_file(template_of(run.request.format, &file.path));
		group_map
			.entry((file.folder.clone(), template))
			.or_default()
			.push(file);
	}
	group_map
}
