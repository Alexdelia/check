use std::os::unix::ffi::OsStrExt as _;
use std::slice;
use std::sync::Arc;

use capture::LocalFuture;
use futures::future::join_all;

use crate::batch::{batch_list, share};
use crate::command_line::{asking_template, takes_one_file, template_of, with_file};
use crate::judged_file::JudgedFile;
use crate::list_place::{ListPlace, NamedSet};
use crate::tool_call::tool_call;
use crate::tool_run::ToolRun;

const LARGEST_SINGLE_COUNT: usize = 64;
const TRY_COUNT: usize = 2;

type FileList = Vec<Arc<JudgedFile>>;

#[derive(Clone, Copy, Debug)]
struct Listing<'run> {
	place: &'run ListPlace,
	run: &'run ToolRun<'run>,
	template: &'run [String],
}

#[derive(Debug)]
struct Listed {
	is_proof: bool,
	named: NamedSet,
}

impl<'run> Listing<'run> {
	fn listed<'call>(
		&'call self,
		batch: &'call [Arc<JudgedFile>],
	) -> LocalFuture<'call, Option<Listed>> {
		Box::pin(async move {
			let root = self.run.request().root;
			let call = tool_call(self.template, root, self.place.folder(), batch);
			let captured = self
				.run
				.captured(self.template, call, self.run.permit().await?)
				.await?;
			let named = self.place.named_set(&captured.stdout, batch);
			let is_clean = captured.passed() && !named.has_stranger;
			Some(Listed {
				is_proof: is_clean && self.place.holds(batch).await,
				named,
			})
		})
	}

	fn unproven_list(self, batch: FileList) -> LocalFuture<'run, FileList> {
		Box::pin(async move {
			let mut unproven_list = Vec::new();
			let mut rest = batch;
			for _ in 0..TRY_COUNT {
				if rest.is_empty() {
					break;
				}
				let Some(listed) = self.listed(&rest).await else {
					return Vec::new();
				};
				let (named_list, other_list): (FileList, FileList) = rest
					.into_iter()
					.partition(|file| listed.named.path_set.contains(&file.path));
				let is_silent = named_list.is_empty();
				unproven_list.extend(named_list);
				if listed.is_proof {
					for file in &other_list {
						self.run.pass(&file.path);
					}
					self.run.progress();
					return unproven_list;
				}
				rest = other_list;
				if is_silent {
					break;
				}
			}
			unproven_list.extend(rest);
			unproven_list
		})
	}
}

pub(crate) fn judge_list<'run>(
	run: &'run ToolRun<'run>,
	file_list: FileList,
) -> LocalFuture<'run, FileList> {
	Box::pin(async move {
		let format = run.request().format;
		let Some(argv) = format
			.list_argv
			.as_ref()
			.filter(|_| file_list.len() > LARGEST_SINGLE_COUNT)
		else {
			return file_list;
		};
		let Some(place) = ListPlace::read(run.request(), &file_list).await else {
			return file_list;
		};
		let template = with_file(argv);
		let (listed_list, mut unproven_list): (FileList, FileList) =
			file_list.into_iter().partition(|file| {
				has_plain_name(file) && template_of(format, &file.path) == format.argv
			});
		let limit = if takes_one_file(&template) {
			1
		} else {
			share(listed_list.len(), run.request().permit_count)
		};
		let listing = Listing {
			place: &place,
			run,
			template: &template,
		};
		let unproven_batch_list = join_all(
			batch_list(listed_list, limit, |file| file.path.as_os_str().len())
				.into_iter()
				.map(|batch| listing.unproven_list(batch)),
		)
		.await;
		unproven_list.extend(unproven_batch_list.into_iter().flatten());
		unproven_list
	})
}

pub(crate) fn is_left_out<'run>(
	run: &'run ToolRun<'run>,
	file: &'run Arc<JudgedFile>,
) -> LocalFuture<'run, Option<bool>> {
	Box::pin(async move {
		let request = run.request();
		let Some(template) = asking_template(request.format, &file.path) else {
			return Some(false);
		};
		let batch = slice::from_ref(file);
		let Some(place) = ListPlace::read(request, batch).await else {
			return Some(false);
		};
		let listing = Listing {
			place: &place,
			run,
			template: &template,
		};
		let listed = listing.listed(batch).await?;
		Some(listed.is_proof && listed.named.path_set.is_empty())
	})
}

fn has_plain_name(file: &JudgedFile) -> bool {
	!file.path.as_os_str().as_bytes().contains(&b'\n')
}
