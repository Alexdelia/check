use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use app::Exit;
use capture::{LocalFuture, on_thread};
use once::Key;
use plan::{PlanState, PlannedCheck, SkipReason};
use setting::{Check, UnitRule};

use crate::cargo_folder::{DOC, cargo_folder};
use crate::check_end::{CheckEnd, Verdict};
use crate::check_run::CheckRun;
use crate::compiled_source::CompiledSource;
use crate::idle_memo::keep_idle_list;
use crate::left_out::left_out_text;
use crate::named_path::named_path_list;
use crate::run_error::RunError;

pub(crate) struct IdleSource<'run> {
	pub end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	pub run: &'run CheckRun<'run>,
}

#[derive(Debug, Default)]
struct Found {
	source: CompiledSource,
	unknown_list: Vec<PathBuf>,
}

impl Found {
	fn add(&mut self, check: &Check, known: Option<CompiledSource>) {
		match known {
			Some(source) => self.source.add(source),
			None if cargo_folder(check) == Some(DOC) => {}
			None => self.unknown_list.push(check.directory.clone()),
		}
	}

	fn is_idle(&self, path: &Path) -> bool {
		!self.source.compiled_set.contains(path)
			&& !self
				.unknown_list
				.iter()
				.any(|folder| path.starts_with(folder))
	}
}

impl IdleSource<'_> {
	fn cargo_check_list(&self) -> impl Iterator<Item = &Check> {
		self.run
			.opened
			.workspace
			.project
			.check_list
			.iter()
			.filter(|check| cargo_folder(check).is_some())
	}

	fn found(&self) -> LocalFuture<'_, Found> {
		Box::pin(async move {
			let mut found = Found::default();
			for check in self.cargo_check_list() {
				let planned = self.planned(check);
				let is_unconcerned = planned.is_some_and(|known| {
					matches!(
						known.state,
						PlanState::Skipped(SkipReason::NoFile | SkipReason::Untouched)
					)
				});
				if !is_unconcerned {
					found.add(check, self.source(planned).await);
				}
			}
			found
		})
	}

	fn is_exception(&self, path: &Path) -> bool {
		self.run.opened.workspace.project.exclude.excludes(path)
			|| self
				.run
				.opened
				.check_list
				.iter()
				.filter(|planned| cargo_folder(&planned.check).is_some())
				.any(|planned| {
					planned.leaves_out(path)
						|| is_left_out(&planned.check, path)
						|| self.is_taken_away(&planned.check, path)
				})
	}

	fn is_taken_away(&self, check: &Check, path: &Path) -> bool {
		let UnitRule::Directory(unit) = &check.unit else {
			return false;
		};
		let tree = &self.run.opened.workspace.listing.tree;
		let is_marked = |folder: &Path| {
			unit.marker_list
				.iter()
				.any(|marker| tree.contains(&folder.join(&marker.path)))
		};
		let is_judged = path
			.ancestors()
			.skip(1)
			.find(|folder| check.folder_set.contains(*folder) || is_marked(folder))
			.is_some_and(|folder| check.folder_set.contains(folder));
		!is_judged && check.own_exclude.excludes(path)
	}

	fn planned(&self, check: &Check) -> Option<&PlannedCheck> {
		self.run
			.opened
			.check_list
			.iter()
			.find(|planned| planned.check.name == check.name)
			.map(AsRef::as_ref)
	}

	fn source<'call>(
		&'call self,
		planned: Option<&'call PlannedCheck>,
	) -> LocalFuture<'call, Option<CompiledSource>> {
		Box::pin(async move {
			let known = planned?;
			let name = &known.check.name;
			let PlanState::Ready(ready) = &known.state else {
				return None;
			};
			if self.end_map.get(name)?.verdict != Verdict::Passed {
				return None;
			}
			let found = self.run.compiled.borrow().get(name).cloned();
			let open_list = ready.run_list.iter().map(|unit| unit.key);
			let unit_list: Vec<Key> = ready
				.passed_list
				.iter()
				.copied()
				.chain(open_list.filter(|_| found.is_none()))
				.collect();
			let store = self.run.opened.store.clone();
			let now = self.run.session.clock().now();
			let mut whole =
				on_thread(move || CompiledSource::recall(&store, unit_list.into_iter(), now))
					.await
					.flatten()
					.ok()??;
			whole.add(found.unwrap_or_default());
			Some(whole)
		})
	}

	pub(crate) fn told(&self) -> LocalFuture<'_, Option<RunError>> {
		Box::pin(async move {
			let found = self.found().await;
			let scope = &self.run.opened.scope;
			let is_whole = scope.whole.is_some();
			let told_set: BTreeSet<PathBuf> = found
				.source
				.idle_set
				.iter()
				.filter(|path| found.is_idle(path) && !self.is_exception(path))
				.filter(|path| is_whole || scope.touched_set.contains(*path))
				.cloned()
				.collect();
			if is_whole
				&& !self.run.compiled.borrow().is_empty()
				&& found.unknown_list.is_empty()
				&& let Err(error) = keep_idle_list(self.run, &told_set).await
			{
				self.run.warn_cache(&error);
			}
			let check = self
				.cargo_check_list()
				.next()
				.filter(|_| !told_set.is_empty())?;
			let error = failure(check, &told_set, is_whole);
			self.run.session.error(None, error.notice());
			Some(error)
		})
	}
}

fn is_left_out(check: &Check, path: &Path) -> bool {
	path.starts_with(&check.directory)
		&& check
			.input
			.as_ref()
			.is_some_and(|rule| !rule.selects_kept(path))
}

fn failure(check: &Check, path_set: &BTreeSet<PathBuf>, is_whole: bool) -> RunError {
	let names = if is_whole {
		path_set
			.iter()
			.map(|path| path.display().to_string())
			.collect::<Vec<_>>()
			.join(", ")
	} else {
		named_path_list(path_set, ", ")
	};
	RunError {
		help: Some(format!(
			"declare it with mod, build it in a check (its feature, --all-targets), or {input} in a cargo check",
			input = left_out_text(check, path_set)
		)),
		..RunError::new(Exit::Code(1), format!("compiled by nothing: {names}"))
	}
}
