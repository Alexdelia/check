use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;

use app::Exit;
use capture::LocalFuture;
use clock::Clock;
use proc::Session;

use crate::EngineHost;
use crate::document::Document;
use crate::fix_pass::{FixPass, RepairRule};
use crate::index_guard::IndexGuard;
use crate::judged_part::{Ended, JudgedPart};
use crate::report_document::{failure_document, joined_document};
use crate::report_file::keep_report;
use crate::run_cut::{CutRule, RunCut};
use crate::run_error::RunError;
use crate::run_hint::RunHint;
use crate::session_part::SessionPart;
use crate::worse_exit::worse_exit;

pub(crate) struct SessionRun<'run> {
	pub clock: &'run dyn Clock,
	pub cut: CutRule,
	pub document: &'run RefCell<Option<Document>>,
	pub folder_parent: PathBuf,
	pub guard: Option<&'run RefCell<Option<IndexGuard>>>,
	pub host: &'run EngineHost<'run>,
	pub repair: RepairRule,
}

#[derive(Clone, Copy)]
struct PartShare<'run> {
	cut: &'run RunCut<'run>,
	earlier_list: &'run [Document],
	told: &'run RefCell<BTreeSet<String>>,
}

impl SessionRun<'_> {
	fn keep(&self, session: &Session<'_>, document: Document) {
		keep_report(session, &document);
		*self.document.borrow_mut() = Some(document);
	}

	fn part_ended<'call>(
		&'call self,
		session: &'call Session<'call>,
		part: SessionPart<'call>,
		share: PartShare<'call>,
	) -> LocalFuture<'call, Ended> {
		Box::pin(async move {
			let pass = FixPass {
				cut: share.cut,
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
					JudgedPart {
						cut: share.cut,
						earlier_list: share.earlier_list,
						hint,
						ref_name: part.ref_name,
						repaired: &repaired,
						session,
						start: self,
						told: share.told,
					}
					.judged()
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
			let spent = self.host.started.saturating_add(self.clock.elapsed());
			session.count_earlier(spent);
			let cut = RunCut::new(session, session.clock(), self.cut, spent);
			let told = RefCell::default();
			let mut exit = Exit::Ok;
			let mut document_list = Vec::new();
			for part in part_list {
				let share = PartShare {
					cut: &cut,
					earlier_list: &document_list,
					told: &told,
				};
				let ended = self.part_ended(session, part, share).await;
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
}

fn refused(session: &Session<'_>, request: &crate::RunRequest, error: &RunError) -> Ended {
	session.error(None, error.notice());
	Ended {
		document: failure_document(error, Some(request)),
		exit: error.exit,
	}
}
