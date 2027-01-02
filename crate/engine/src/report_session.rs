use std::cell::RefCell;
use std::path::{Path, PathBuf};

use app::{Context, Exit, OpenedRun, opened_report_session_run};
use notification::{Notification, notification_due, notify};
use tempfile::env::temp_dir;
use ui::{ReportConfig, ReportStream};

use crate::document::Document;
use crate::index_guard::IndexGuard;
use crate::report_document::{document_value, failure_document};
use crate::report_setting;
use crate::run::{Start, printed};
use crate::run_error::RunError;
use crate::session_part::SessionPart;
use crate::session_run::SessionRun;

pub(crate) struct ReportSession<'run> {
	pub part_list: Vec<SessionPart<'run>>,
	pub start: &'run Start<'run>,
}

impl ReportSession<'_> {
	pub(crate) fn run(self, context: &mut Context<'_>) -> Exit {
		let start = self.start;
		let document: RefCell<Option<Document>> = RefCell::new(None);
		let guard: RefCell<Option<IndexGuard>> = RefCell::new(None);
		let run_dir: RefCell<Option<PathBuf>> = RefCell::new(None);
		let setting = report_setting(context, start.request.run.verbose);
		let config = if start.wants_json() {
			ReportConfig {
				stream: ReportStream::Silent,
				..setting
			}
		} else {
			setting
		};
		let session_run = SessionRun {
			clock: &**start.clock,
			cut: start.request.run.cut,
			document: &document,
			folder_parent: folder_parent(context),
			guard: start.guards_index.then_some(&guard),
			host: start.host,
			repair: start.repair.clone(),
		};
		let part_list = self.part_list;
		let ended = opened_report_session_run(
			context.reborrowed(),
			ui::label!("check"),
			start.argument_list,
			start.option,
			config,
			&|run: &OpenedRun| *run_dir.borrow_mut() = Some(run.run_dir.clone()),
			async |session, _| session_run.performed(session, part_list).await,
		);
		let exit = told(start, context, document.take(), ended);
		notified(start, context, exit, run_dir.take().as_deref());
		guard
			.take()
			.filter(|_| exit == Exit::Ok)
			.and_then(|known| known.change())
			.map_or(exit, |error| start.refused(context, &error))
	}
}

fn folder_parent(context: &Context<'_>) -> PathBuf {
	temp_dir().join(format!("check-{uid}.tmp", uid = context.env.uid))
}

fn notified(start: &Start<'_>, context: &mut Context<'_>, exit: Exit, run_dir: Option<&Path>) {
	let elapsed = start.host.started.saturating_add(start.clock.elapsed());
	if !notification_due(elapsed, exit, context.env.ui.claude_code) {
		return;
	}
	let target = context
		.env
		.cwd
		.as_ref()
		.ok()
		.and_then(|folder| folder.file_name())
		.map(|name| name.to_string_lossy().into_owned());
	let notification = Notification {
		command: "check",
		target: target.as_deref(),
	};
	let ended = start.clock.now();
	let known_dir = run_dir.filter(|folder| folder.is_dir());
	notify(context, start.option, &notification, exit, known_dir, ended);
}

fn told(
	start: &Start<'_>,
	context: &mut Context<'_>,
	document: Option<Document>,
	exit: Exit,
) -> Exit {
	if !start.wants_json() {
		return exit;
	}
	let known = document.unwrap_or_else(|| {
		let message = "the run could not start, stderr has the cause";
		failure_document(
			&RunError::new(exit, message.to_owned()),
			Some(start.request),
		)
	});
	printed(
		context,
		&format!("{document}\n", document = document_value(&known)),
		exit,
	)
}
