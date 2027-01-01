use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use app::Exit;
use capture::LocalFuture;
use clock::Clock;
use proc::Session;
use ui::{prose, resource};

use crate::EngineHost;
use crate::absent_tool::absent_tool_text;
use crate::check_end::{CheckEnd, Warning};
use crate::check_graph::CheckGraph;
use crate::check_run::CheckRun;
use crate::disabled_row::tell_disabled;
use crate::document::{Document, DocumentError};
use crate::finding_view::counted;
use crate::fix_pass::{FixPass, RepairRule, Repaired};
use crate::idle_source::IdleSource;
use crate::index_guard::IndexGuard;
use crate::outside_start::remember_outside;
use crate::ref_name::RefName;
use crate::report_document::{
	DocumentSource, document_error, document_value, failure_document, joined_document,
};
use crate::row_end::RowTeller;
use crate::run_error::RunError;
use crate::run_hint::RunHint;
use crate::run_outcome::RunOutcome;
use crate::session_part::SessionPart;
use crate::shell_row::tell_shell;
use crate::worse_exit::worse_exit;

const FIXED_LIMIT: usize = 10;
const INTERRUPT: i32 = 2;
const REPORT_NAME: &str = "report.json";

pub(crate) struct SessionRun<'run> {
	pub clock: &'run dyn Clock,
	pub document: &'run RefCell<Option<Document>>,
	pub folder_parent: PathBuf,
	pub guard: Option<&'run RefCell<Option<IndexGuard>>>,
	pub host: &'run EngineHost<'run>,
	pub repair: RepairRule,
}

struct Ended {
	document: Document,
	exit: Exit,
}

struct Judged<'run> {
	end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	error: Option<RunError>,
	exit: Exit,
	ref_name: RefName<'run>,
	repaired: &'run Repaired,
	shell_log: Option<PathBuf>,
	warning_list: Vec<String>,
}

impl SessionRun<'_> {
	fn ended(&self, session: &Session<'_>, judged: Judged<'_>) -> Ended {
		let is_stopped = session.proceed().is_err();
		let exit = if is_stopped {
			Exit::signaled(INTERRUPT)
		} else {
			judged
				.error
				.as_ref()
				.map_or(judged.exit, |error| error.exit)
		};
		let document = DocumentSource {
			duration: self.host.started.saturating_add(self.clock.elapsed()),
			end_map: judged.end_map,
			error: is_stopped
				.then(|| DocumentError {
					message: "interrupted".to_owned(),
					..DocumentError::default()
				})
				.or_else(|| judged.error.as_ref().map(document_error)),
			exit,
			fixed_list: &judged.repaired.path_list,
			opened: &judged.repaired.opened,
			ref_name: judged.ref_name,
			run_dir: Some(session.run_dir()),
			shell_log: judged.shell_log,
			warning_list: judged.warning_list,
		}
		.document();
		Ended { document, exit }
	}

	fn index_change<'call>(
		&'call self,
		session: &'call Session<'call>,
		exit: Exit,
		repaired: &'call Repaired,
	) -> LocalFuture<'call, Option<RunError>> {
		Box::pin(async move {
			let place = self.guard.filter(|_| exit == Exit::Ok)?;
			let guard = IndexGuard::of(&repaired.opened.workspace);
			let change = guard.change_on_thread().await;
			*place.borrow_mut() = Some(guard);
			if let Some(error) = &change {
				session.error(None, error.notice());
			}
			change
		})
	}

	fn judged<'call>(
		&'call self,
		session: &'call Session<'call>,
		hint: RunHint<'call>,
		ref_name: RefName<'call>,
		repaired: &'call Repaired,
		told: &'call RefCell<BTreeSet<String>>,
	) -> LocalFuture<'call, Ended> {
		Box::pin(async move {
			let opened = &repaired.opened;
			let run = CheckRun::new(
				session,
				self.host,
				opened,
				hint.request.run,
				self.folder_parent.clone(),
				ref_name,
			);
			tell_warning(&run, &repaired.warning_list, told);
			let shell_log = tell_shell(&run);
			tell_disabled(&run);
			let teller = RowTeller::new(hint, ref_name);
			remember_outside(&run).await;
			let end_map = CheckGraph::new(&run, &teller).end_map().await;
			run.tell_unowned();
			let outcome = RunOutcome {
				end_map: &end_map,
				hidden: teller.view.hidden(),
				hint,
			};
			outcome.tell(&run);
			self.tell_fixed(session, &repaired.path_list);
			let idle = IdleSource {
				end_map: &end_map,
				run: &run,
			}
			.told()
			.await;
			let idle_exit = idle.as_ref().map_or(Exit::Ok, |error| error.exit);
			let exit = worse_exit(outcome.exit(), idle_exit);
			tell_absent_tool(&run, told);
			let warning_list = document_warning_list(&run, &end_map);
			run.finish().await;
			let change = self.index_change(session, exit, repaired).await;
			self.ended(
				session,
				Judged {
					end_map: &end_map,
					error: idle.or(change),
					exit,
					ref_name,
					repaired,
					shell_log,
					warning_list,
				},
			)
		})
	}

	fn keep(&self, session: &Session<'_>, document: Document) {
		let text = format!("{document}\n", document = document_value(&document));
		if let Err(error) = fs::write(session.run_dir().join(REPORT_NAME), text) {
			session.warn(
				None,
				prose!("cannot write the report: {}", resource::io_error(&error)),
			);
		}
		*self.document.borrow_mut() = Some(document);
	}

	fn part_ended<'call>(
		&'call self,
		session: &'call Session<'call>,
		part: SessionPart<'call>,
		told: &'call RefCell<BTreeSet<String>>,
	) -> LocalFuture<'call, Ended> {
		Box::pin(async move {
			let pass = FixPass {
				folder_parent: &self.folder_parent,
				host: self.host,
				request: part.request,
				rule: &self.repair,
				session,
				source: &part.source,
			};
			match pass.repaired(part.opened).await {
				Ok(repaired) => {
					let hint = RunHint {
						opened: &repaired.opened,
						request: part.request,
					};
					self.judged(session, hint, part.ref_name, &repaired, told)
						.await
				}
				Err(error) => refused(session, part.request, &error),
			}
		})
	}

	pub(crate) fn performed<'call>(
		&'call self,
		session: &'call Session<'call>,
		part_list: Vec<SessionPart<'call>>,
	) -> LocalFuture<'call, Exit> {
		Box::pin(async move {
			session.count_earlier(self.host.started.saturating_add(self.clock.elapsed()));
			let told = RefCell::default();
			let mut exit = Exit::Ok;
			let mut document_list = Vec::new();
			for part in part_list {
				let ended = self.part_ended(session, part, &told).await;
				exit = worse_exit(exit, ended.exit);
				document_list.push(ended.document);
				if session.proceed().is_err() {
					break;
				}
			}
			if let Some(document) = joined_document(document_list) {
				self.keep(session, document);
			}
			exit
		})
	}

	fn tell_fixed(&self, session: &Session<'_>, path_list: &[PathBuf]) {
		let limit = if self.repair.tells_all() {
			usize::MAX
		} else {
			FIXED_LIMIT
		};
		for path in path_list.iter().take(limit) {
			session.warn(None, prose!("fixed {}", resource::path::file(path)));
		}
		let hidden = path_list.len().saturating_sub(limit);
		if hidden > 0 {
			session.warn(None, prose!("+{} more fixed", counted(hidden)));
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
			.map(move |warning| format!("{name}: {message}", message = warning.message))
	});
	run.warning_list
		.borrow()
		.iter()
		.cloned()
		.chain(row_warning)
		.collect()
}

fn refused(session: &Session<'_>, request: &crate::RunRequest, error: &RunError) -> Ended {
	session.error(None, error.notice());
	Ended {
		document: failure_document(error, Some(request)),
		exit: error.exit,
	}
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
