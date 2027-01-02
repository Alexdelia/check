use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::path::{Path, PathBuf};

use capture::{LocalFuture, on_thread};
use verdict::{JudgeEnd, Subject};

use crate::loss::is_lossy;
use crate::overlay::Overlay;
use crate::{
	FileChange, FormatRequest, PolicyTask, Reader, Repair, RepairRequest, Rewrite, Unsettled,
	UnsettledCause, judge_format, judge_policy,
};

type NameMap = BTreeMap<PathBuf, Vec<String>>;

pub(crate) struct RepairRun<'run> {
	author_map: NameMap,
	changing_map: NameMap,
	excused_set: BTreeSet<(usize, PathBuf)>,
	judged_map: BTreeMap<PathBuf, Vec<u8>>,
	overlay: Overlay,
	refused_map: NameMap,
	request: &'run RepairRequest<'run>,
	scope: Option<BTreeSet<PathBuf>>,
}

impl<'run> RepairRun<'run> {
	fn add_change(&mut self, name: &str, change: FileChange) {
		add_name(&mut self.author_map, &change.path, name);
		add_name(&mut self.changing_map, &change.path, name);
		let _: &mut Vec<u8> = self
			.judged_map
			.entry(change.path.clone())
			.or_insert(change.judged);
		self.overlay.put(change.path, change.content);
	}

	fn doubt<'call>(
		&'call mut self,
		format: usize,
		request: &'call FormatRequest<'run>,
		doubtful_list: Vec<Subject>,
		end: &'call JudgeEnd,
	) -> LocalFuture<'call, Option<()>> {
		Box::pin(async move {
			if doubtful_list.is_empty() {
				return Some(());
			}
			let before = if *end == JudgeEnd::TimedOut {
				None
			} else {
				Some(judged(request, self.request.reader, &doubtful_list).await?)
			};
			for subject in doubtful_list {
				let was_readable = before
					.as_ref()
					.is_none_or(|rewrite| is_answered(rewrite, &subject));
				let Some(path) = subject.path() else {
					continue;
				};
				if was_readable {
					add_name(&mut self.refused_map, path, &request.check.name);
				} else {
					let _: bool = self.excused_set.insert((format, path.to_path_buf()));
				}
			}
			Some(())
		})
	}

	fn doubtful_list(&self, format: usize, asked: &[Subject], rewrite: &Rewrite) -> Vec<Subject> {
		asked
			.iter()
			.filter(|subject| {
				subject.path().is_some_and(|path| {
					self.judged_map.contains_key(path)
						&& !self.excused_set.contains(&(format, path.to_path_buf()))
				}) && !is_answered(rewrite, subject)
			})
			.cloned()
			.collect()
	}

	pub(crate) fn finish(mut self) -> Repair {
		let mut repair = Repair::default();
		let mut content_map = self.overlay.clone().into_content_map();
		for (path, judged) in mem::take(&mut self.judged_map) {
			let change = FileChange {
				content: content_map.remove(&path).unwrap_or_default(),
				judged,
				path,
			};
			match self.refusal(&change) {
				Some((cause, name_list)) => repair.unsettled_list.push(Unsettled {
					cause,
					name_list,
					path: change.path,
				}),
				None if change.content == change.judged => {}
				None => repair.change_list.push(change),
			}
		}
		repair
	}

	fn format<'call>(
		&'call mut self,
		format: usize,
		request: &'call FormatRequest<'run>,
	) -> LocalFuture<'call, Option<()>> {
		Box::pin(async move {
			let asked: Vec<Subject> = request
				.subject_list
				.iter()
				.filter(|subject| subject.path().is_some_and(|path| self.is_asked(path)))
				.cloned()
				.collect();
			if asked.is_empty() {
				return Some(());
			}
			let reader = self.overlay.reader();
			let rewrite = judged(request, &reader, &asked).await?;
			let doubtful_list = self.doubtful_list(format, &asked, &rewrite);
			for change in rewrite.change_list {
				self.add_change(&request.check.name, change);
			}
			self.doubt(format, request, doubtful_list, &rewrite.judgment.end)
				.await
		})
	}

	fn is_asked(&self, path: &Path) -> bool {
		self.scope.as_ref().is_none_or(|scope| scope.contains(path))
	}

	pub(crate) fn is_settled(&self) -> bool {
		self.changing_map.is_empty()
	}

	pub(crate) fn new(request: &'run RepairRequest<'run>) -> Self {
		Self {
			author_map: NameMap::new(),
			changing_map: NameMap::new(),
			excused_set: BTreeSet::new(),
			judged_map: BTreeMap::new(),
			overlay: Overlay::new(request.reader),
			refused_map: NameMap::new(),
			request,
			scope: None,
		}
	}

	fn policy_list(&mut self) -> LocalFuture<'_, Option<()>> {
		Box::pin(async move {
			let asked_list: Vec<PolicyTask> = self
				.request
				.policy_list
				.iter()
				.filter(|task| task.policy.repairs())
				.map(|task| PolicyTask {
					path_list: task
						.path_list
						.iter()
						.filter(|path| self.is_asked(path))
						.cloned()
						.collect(),
					policy: task.policy.clone(),
					state_map: task.state_map.clone(),
				})
				.collect();
			let name_list: Vec<&str> = asked_list.iter().map(|task| task.policy.name()).collect();
			let task_list = asked_list.clone();
			let reader = self.overlay.reader();
			let clock = self.request.clock.detached();
			let thread_count = self.request.thread_count;
			let judged_list =
				on_thread(move || judge_policy(&task_list, &reader, thread_count, &*clock))
					.await
					.ok()?;
			for (name, judged) in name_list.into_iter().zip(judged_list) {
				for change in judged.rewrite.change_list {
					self.add_change(name, change);
				}
			}
			Some(())
		})
	}

	fn refusal(&mut self, change: &FileChange) -> Option<(UnsettledCause, Vec<String>)> {
		let FileChange {
			content,
			judged,
			path,
		} = change;
		let rule = self.request.held_map.get(path).copied();
		let author_list = self.author_map.remove(path);
		if let Some(cause) = UnsettledCause::against_change(rule, judged)
			.or_else(|| UnsettledCause::against_change(None, content))
			.filter(|_| content != judged)
		{
			return Some((cause, author_list.unwrap_or_default()));
		}
		[
			(UnsettledCause::Refused, self.refused_map.remove(path)),
			(UnsettledCause::Endless, self.changing_map.remove(path)),
			(
				UnsettledCause::Lossy,
				author_list.filter(|_| is_lossy(judged, content)),
			),
		]
		.into_iter()
		.find_map(|(cause, name_list)| name_list.map(|found| (cause, found)))
	}

	pub(crate) fn round(&mut self) -> LocalFuture<'_, Option<()>> {
		Box::pin(async move {
			let changing_map = mem::take(&mut self.changing_map);
			if !self.judged_map.is_empty() {
				self.scope = Some(
					changing_map
						.into_keys()
						.filter(|path| !self.refused_map.contains_key(path))
						.collect(),
				);
			}
			self.policy_list().await?;
			for (format, request) in self.request.format_list.iter().enumerate() {
				self.format(format, request).await?;
			}
			Some(())
		})
	}
}

fn add_name(name_map: &mut NameMap, path: &Path, name: &str) {
	let name_list = name_map.entry(path.to_path_buf()).or_default();
	if !name_list.iter().any(|known| known == name) {
		name_list.push(name.to_owned());
	}
}

fn is_answered(rewrite: &Rewrite, subject: &Subject) -> bool {
	rewrite.judgment.passed_list.contains(subject)
		|| rewrite
			.change_list
			.iter()
			.any(|change| Some(change.path.as_path()) == subject.path())
}

fn judged<'call>(
	request: &'call FormatRequest<'_>,
	reader: &'call Reader,
	subject_list: &'call [Subject],
) -> LocalFuture<'call, Option<Rewrite>> {
	Box::pin(async move {
		let narrowed = FormatRequest {
			reader,
			subject_list,
			..*request
		};
		let rewrite = judge_format(&narrowed).await;
		(rewrite.judgment.end != JudgeEnd::Stopped).then_some(rewrite)
	})
}
