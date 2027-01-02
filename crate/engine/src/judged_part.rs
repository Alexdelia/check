use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

use app::Exit;
use capture::LocalFuture;
use proc::Session;
use ui::{prose, resource};

use crate::absent_tool::absent_tool_text;
use crate::check_book::{CheckBook, EndMap};
use crate::check_end::{CheckEnd, Warning};
use crate::check_graph::CheckGraph;
use crate::check_run::CheckRun;
use crate::disabled_row::tell_disabled;
use crate::document::{Document, DocumentError};
use crate::finding_view::counted;
use crate::fix_pass::Repaired;
use crate::idle_source::IdleSource;
use crate::index_guard::IndexGuard;
use crate::outside_start::remember_outside;
use crate::ref_name::RefName;
use crate::report_document::{DocumentSource, document_error, joined_document};
use crate::report_file::keep_report;
use crate::row_end::RowTeller;
use crate::run_cut::RunCut;
use crate::run_error::RunError;
use crate::run_hint::RunHint;
use crate::run_outcome::RunOutcome;
use crate::session_run::SessionRun;
use crate::shell_row::tell_shell;
use crate::staged_part::nothing_left_text;
use crate::worktree_memory::WorktreeMemory;
use crate::worse_exit::worse_exit;

const FIXED_LIMIT: usize = 10;
const INTERRUPT: i32 = 2;
const NOT_ENDED: &str = "the run has not ended";

pub(crate) struct Ended {
	pub document: Document,
	pub exit: Exit,
}

pub(crate) struct JudgedPart<'run> {
	pub cut: &'run RunCut<'run>,
	pub earlier_list: &'run [Document],
	pub hint: RunHint<'run>,
	pub ref_name: RefName<'run>,
	pub repaired: &'run Repaired,
	pub session: &'run Session<'run>,
	pub start: &'run SessionRun<'run>,
	pub told: &'run RefCell<BTreeSet<String>>,
}

struct Judged<'run> {
	end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	error: Option<RunError>,
	exit: Exit,
	shell_log: Option<PathBuf>,
	warning_list: Vec<String>,
}

impl<'run> JudgedPart<'run> {
	fn check_run(&self) -> CheckRun<'run> {
		CheckRun {
			memory: WorktreeMemory::of(&self.repaired.opened),
			..CheckRun::new(
				self.cut,
				self.session,
				self.start.host,
				&self.repaired.opened,
				self.hint.request.run,
				self.start.folder_parent.clone(),
				self.ref_name,
			)
		}
	}

	fn ended(&self, judged: Judged<'_>) -> Ended {
		let is_stopped = self.session.proceed().is_err();
		let exit = if is_stopped {
			Exit::signaled(INTERRUPT)
		} else {
			judged
				.error
				.as_ref()
				.map_or(judged.exit, |error| error.exit)
		};
		let document = DocumentSource {
			duration: self
				.start
				.host
				.started
				.saturating_add(self.start.clock.elapsed()),
			end_map: judged.end_map,
			error: is_stopped
				.then(|| DocumentError {
					message: "interrupted".to_owned(),
					..DocumentError::default()
				})
				.or_else(|| judged.error.as_ref().map(document_error)),
			exit,
			fixed_list: &self.repaired.path_list,
			opened: &self.repaired.opened,
			ref_name: self.ref_name,
			run_dir: self.session.has_log().then(|| self.session.run_dir()),
			shell_log: judged.shell_log,
			warning_list: judged.warning_list,
		}
		.document();
		Ended { document, exit }
	}

	fn index_change(&self, exit: Exit) -> LocalFuture<'_, Option<RunError>> {
		Box::pin(async move {
			let place = self.start.guard.filter(|_| exit == Exit::Ok)?;
			let guard = IndexGuard::of(&self.repaired.opened.workspace);
			let change = guard.change_on_thread().await;
			*place.borrow_mut() = Some(guard);
			if let Some(error) = &change {
				self.session.error(None, error.notice());
			}
			if change.is_some() {
				return change;
			}
			let text =
				nothing_left_text(&self.repaired.opened.workspace, &self.repaired.path_list)?;
			let error = RunError::new(Exit::Code(1), text);
			self.session.error(None, error.notice());
			Some(error)
		})
	}

	pub(crate) fn judged(&self) -> LocalFuture<'_, Ended> {
		Box::pin(async move {
			let run = self.check_run();
			tell_warning(&run, &self.repaired.warning_list, self.told);
			let shell_log = tell_shell(&run);
			tell_disabled(&run);
			let teller = RowTeller::new(self.hint, self.ref_name);
			remember_outside(&run).await;
			let settled = |known: &EndMap| self.keep_open(known);
			let end_map = CheckGraph::new(&run, CheckBook::new(&run, &teller, &settled))
				.end_map()
				.await;
			run.tell_unowned();
			let outcome = RunOutcome {
				end_map: &end_map,
				hidden: teller.view.hidden(),
				hint: self.hint,
			};
			outcome.tell(&run);
			self.tell_fixed();
			let idle = IdleSource {
				end_map: &end_map,
				run: &run,
			}
			.told()
			.await;
			let idle_exit = idle.as_ref().map_or(Exit::Ok, |error| error.exit);
			let exit = worse_exit(outcome.exit(), idle_exit);
			tell_absent_tool(&run, self.told);
			let warning_list = document_warning_list(&run, &end_map);
			run.finish().await;
			let change = self.index_change(exit).await;
			self.ended(Judged {
				end_map: &end_map,
				error: idle.or(change),
				exit,
				shell_log,
				warning_list,
			})
		})
	}

	fn keep_open(&self, end_map: &EndMap) {
		if !self.session.has_log() {
			return;
		}
		let document = DocumentSource {
			duration: self
				.start
				.host
				.started
				.saturating_add(self.start.clock.elapsed()),
			end_map,
			error: Some(DocumentError {
				message: NOT_ENDED.to_owned(),
				..DocumentError::default()
			}),
			exit: Exit::TempFail,
			fixed_list: &self.repaired.path_list,
			opened: &self.repaired.opened,
			ref_name: self.ref_name,
			run_dir: Some(self.session.run_dir()),
			shell_log: None,
			warning_list: Vec::new(),
		}
		.document();
		let whole = [self.earlier_list, &[document]].concat();
		if let Some(known) = joined_document(whole) {
			keep_report(self.session, &known);
		}
	}

	fn tell_fixed(&self) {
		let path_list = &self.repaired.path_list;
		let limit = if self.start.repair.tells_all() {
			usize::MAX
		} else {
			FIXED_LIMIT
		};
		for path in path_list.iter().take(limit) {
			self.session
				.warn(None, prose!("fixed {}", resource::path::file(path)));
		}
		let hidden = path_list.len().saturating_sub(limit);
		if hidden > 0 {
			self.session
				.warn(None, prose!("+{} more fixed", counted(hidden)));
		}
	}
}

fn document_warning_list(
	run: &CheckRun<'_>,
	end_map: &BTreeMap<String, Rc<CheckEnd>>,
) -> Vec<String> {
	let row_warning = end_map.iter().flat_map(|(name, end)| {
		end.warning_list
			.iter()
			.map(move |warning| warning.named(name))
	});
	run.warning_list
		.borrow()
		.iter()
		.cloned()
		.chain(row_warning)
		.collect()
}

fn tell_absent_tool(run: &CheckRun<'_>, told: &RefCell<BTreeSet<String>>) {
	if let Some(text) = absent_tool_text(run.opened)
		&& told.borrow_mut().insert(text.clone())
	{
		run.warn_once(&Warning::new(text));
	}
}

fn tell_warning(run: &CheckRun<'_>, repair_list: &[String], told: &RefCell<BTreeSet<String>>) {
	for warning in run.opened.warning_list.iter().chain(repair_list) {
		if told.borrow_mut().insert(warning.clone()) {
			run.warn_once(&Warning::new(warning.clone()));
		}
	}
}
