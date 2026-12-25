use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use app::Exit;
use capture::LocalFuture;
use clock::Clock;
use proc::Session;
use ui::{prose, resource};

use crate::check_end::{CheckEnd, Warning};
use crate::check_graph::CheckGraph;
use crate::check_run::CheckRun;
use crate::document::{Document, DocumentError};
use crate::finding_view::{FindingView, counted};
use crate::fix_pass::{FixPass, RepairRule, Repaired};
use crate::opened::{Opened, ProjectSource};
use crate::report_document::{DocumentSource, document_value, failure_document};
use crate::row_end::RowTeller;
use crate::run_error::RunError;
use crate::run_outcome::{RunOutcome, tell_shell};
use crate::{EngineHost, RunRequest};

const FIXED_LIMIT: usize = 10;
const INTERRUPT: i32 = 2;
const REPORT_NAME: &str = "report.json";

pub(crate) struct SessionRun<'run> {
	pub clock: &'run dyn Clock,
	pub document: &'run RefCell<Option<Document>>,
	pub folder_parent: PathBuf,
	pub host: &'run EngineHost<'run>,
	pub repair: RepairRule,
	pub request: &'run RunRequest,
	pub source: &'run ProjectSource,
}

struct Ended<'run> {
	end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	exit: Exit,
	fixed_list: &'run [PathBuf],
	opened: &'run Opened,
	warning_list: Vec<String>,
}

impl SessionRun<'_> {
	fn ended(&self, session: &Session<'_>, ended: Ended<'_>) -> Exit {
		let is_stopped = session.proceed().is_err();
		let exit = if is_stopped {
			Exit::signaled(INTERRUPT)
		} else {
			ended.exit
		};
		let document = DocumentSource {
			duration: self.host.started.saturating_add(self.clock.elapsed()),
			end_map: ended.end_map,
			error: is_stopped.then(|| DocumentError {
				message: "interrupted".to_owned(),
				..DocumentError::default()
			}),
			exit,
			fixed_list: ended.fixed_list,
			opened: ended.opened,
			run_dir: Some(session.run_dir()),
			warning_list: ended.warning_list,
		}
		.document();
		self.keep(session, document);
		exit
	}

	fn judged<'call>(
		&'call self,
		session: &'call Session<'call>,
		repaired: &'call Repaired,
	) -> LocalFuture<'call, Exit> {
		Box::pin(async move {
			let opened = &repaired.opened;
			let run = CheckRun::new(
				session,
				self.host,
				opened,
				self.request.run,
				self.folder_parent.clone(),
			);
			for warning in opened.warning_list.iter().chain(&repaired.warning_list) {
				run.warn_once(&Warning::new(warning.clone()));
			}
			tell_shell(session, &opened.workspace);
			let teller = RowTeller {
				scope: &opened.scope,
				view: FindingView::default(),
			};
			let end_map = CheckGraph::new(&run, &teller).end_map().await;
			let outcome = RunOutcome {
				end_map: &end_map,
				hidden: teller.view.hidden(),
				is_repaired: self.request.fix,
				opened,
			};
			outcome.tell(&run);
			let limit = if self.repair.tells_all() {
				usize::MAX
			} else {
				FIXED_LIMIT
			};
			tell_fixed(session, &repaired.path_list, limit);
			let exit = outcome.exit();
			let warning_list = document_warning_list(&run, &end_map);
			run.finish().await;
			self.ended(
				session,
				Ended {
					end_map: &end_map,
					exit,
					fixed_list: &repaired.path_list,
					opened,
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

	pub(crate) fn performed<'call>(
		&'call self,
		session: &'call Session<'call>,
		opened: Opened,
	) -> LocalFuture<'call, Exit> {
		Box::pin(async move {
			session.count_earlier(self.host.started.saturating_add(self.clock.elapsed()));
			let pass = FixPass {
				folder_parent: &self.folder_parent,
				host: self.host,
				request: self.request,
				rule: &self.repair,
				session,
				source: self.source,
			};
			match pass.repaired(opened).await {
				Ok(repaired) => self.judged(session, &repaired).await,
				Err(error) => self.refused(session, &error),
			}
		})
	}

	fn refused(&self, session: &Session<'_>, error: &RunError) -> Exit {
		session.error(None, error.notice());
		self.keep(session, failure_document(error, Some(self.request)));
		error.exit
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

fn tell_fixed(session: &Session<'_>, path_list: &[PathBuf], limit: usize) {
	for path in path_list.iter().take(limit) {
		session.warn(None, prose!("fixed {}", resource::path::file(path)));
	}
	let hidden = path_list.len().saturating_sub(limit);
	if hidden > 0 {
		session.warn(None, prose!("+{} more fixed", counted(hidden)));
	}
}
