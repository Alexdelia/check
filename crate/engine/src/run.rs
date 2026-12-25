use std::cell::RefCell;
use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use app::{Context, Exit, OpenedRun, fail_with_help, opened_report_session_run};
use clock::Clock;
use notification::{Notification, notification_due, notify};
use plan::{PlanState, SkipReason};
use setting::Stage;
use ui::{OutputOption, ReportConfig, ReportStream};
use workspace::Target;

use crate::document::Document;
use crate::fix_pass::RepairRule;
use crate::opened::{Opened, Opening, ProjectSource};
use crate::pinned::PinnedRun;
use crate::plan_view::plan_text;
use crate::report_document::{DocumentSource, document_value, failure_document};
use crate::run_error::RunError;
use crate::session_run::SessionRun;
use crate::{EngineHost, Output, RunRequest, report_setting};

pub(crate) struct Start<'run> {
	pub argument_list: &'run [OsString],
	pub clock: &'run Arc<dyn Clock>,
	pub host: &'run EngineHost<'run>,
	pub needs_setting: bool,
	pub option: OutputOption,
	pub repair: RepairRule,
	pub request: &'run RunRequest,
	pub stdin: &'run [u8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StartEnd {
	Pinned(Exit),
	Ran(Exit),
}

impl StartEnd {
	pub(crate) const fn exit(self) -> Exit {
		match self {
			Self::Pinned(exit) | Self::Ran(exit) => exit,
		}
	}
}

impl Start<'_> {
	fn has_nothing_to_say(&self, opened: &Opened) -> bool {
		self.request.option.stage == Stage::Message
			&& opened.check_list.iter().all(|planned| {
				matches!(
					planned.state,
					PlanState::Skipped(SkipReason::NoFile | SkipReason::Untouched)
				)
			})
	}

	fn notified(&self, context: &mut Context<'_>, exit: Exit, run_dir: Option<&Path>) {
		let elapsed = self.host.started.saturating_add(self.clock.elapsed());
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
		let ended = self.clock.now();
		notify(context, self.option, &notification, exit, run_dir, ended);
	}

	fn opening(
		&self,
		context: &mut Context<'_>,
		source: &ProjectSource,
	) -> Result<Opening, RunError> {
		if self.request.fix && self.request.open.target != Target::Worktree {
			return Err(RunError::usage(
				"--fix repairs the worktree only",
				"--fix repairs the worktree: leave out --staged",
			));
		}
		let stdio = RefCell::new(&mut *context.stdio);
		source.opening(self.request, &|notice| {
			let _: Option<()> = stdio
				.borrow_mut()
				.machine()
				.err(&format!("{notice}\n"))
				.ok();
		})
	}

	fn planned(&self, context: &mut Context<'_>, opened: &Opened, is_json: bool) -> Exit {
		let text = if is_json {
			let document = DocumentSource {
				duration: self.host.started.saturating_add(self.clock.elapsed()),
				end_map: &BTreeMap::new(),
				error: None,
				exit: Exit::Ok,
				fixed_list: &[],
				opened,
				run_dir: None,
				warning_list: opened.warning_list.clone(),
			}
			.document();
			format!("{document}\n", document = document_value(&document))
		} else {
			plan_text(opened)
		};
		printed(context, &text, Exit::Ok)
	}

	pub(crate) fn refused(&self, context: &mut Context<'_>, error: &RunError) -> Exit {
		if error.is_missing_setting && !self.needs_setting {
			let text = "check: no check.toml, nothing to do\n";
			let _: Option<()> = context.stdio.machine().err(text).ok();
			return Exit::Ok;
		}
		if self.wants_json() {
			let document = document_value(&failure_document(error, Some(self.request)));
			return printed(context, &format!("{document}\n"), error.exit);
		}
		let mode = ui::mode(
			&self.option,
			context.stdio.terminal(),
			&context.env.ui,
			context.theme,
		);
		fail_with_help(context.stdio, mode, &error.notice(), error.exit)
	}

	pub(crate) fn run(&self, context: &mut Context<'_>) -> StartEnd {
		let source = ProjectSource::new(self.host, Arc::clone(self.clock), context.runtime);
		let opening = self.opening(context, &source);
		if let Some(interrupt) = source.interrupt() {
			let exit = Exit::signaled(interrupt.number());
			let error = RunError::new(exit, "interrupted while the dev shell was built".to_owned());
			return StartEnd::Ran(self.refused(context, &error));
		}
		match opening {
			Err(error) => StartEnd::Ran(self.refused(context, &error)),
			Ok(Opening::Pinned(program)) => {
				let pinned = PinnedRun {
					argument_list: self.argument_list,
					host: self.host,
					program: &program,
					stdin: self.stdin,
				};
				StartEnd::Pinned(
					pinned
						.run(context.stdio)
						.unwrap_or_else(|error| self.refused(context, &error)),
				)
			}
			Ok(Opening::Ready(opened)) if self.has_nothing_to_say(&opened) => {
				StartEnd::Ran(Exit::Ok)
			}
			Ok(Opening::Ready(opened)) => StartEnd::Ran(match self.request.run.output {
				Output::Plan { json } => self.planned(context, &opened, json),
				Output::Json | Output::Report => self.session(context, &source, *opened),
			}),
		}
	}

	fn session(&self, context: &mut Context<'_>, source: &ProjectSource, opened: Opened) -> Exit {
		let document: RefCell<Option<Document>> = RefCell::new(None);
		let run_dir: RefCell<Option<PathBuf>> = RefCell::new(None);
		let setting = report_setting(context, self.request.run.verbose);
		let config = if self.wants_json() {
			ReportConfig {
				stream: ReportStream::Silent,
				..setting
			}
		} else {
			setting
		};
		let session_run = SessionRun {
			clock: &**self.clock,
			document: &document,
			folder_parent: folder_parent(context),
			host: self.host,
			repair: self.repair.clone(),
			request: self.request,
			source,
		};
		let ended = opened_report_session_run(
			context.reborrowed(),
			ui::label!("check"),
			self.argument_list,
			self.option,
			config,
			&|run: &OpenedRun| *run_dir.borrow_mut() = Some(run.run_dir.clone()),
			async |session, _| session_run.performed(session, opened).await,
		);
		let exit = self.told(context, document.take(), ended);
		self.notified(context, exit, run_dir.take().as_deref());
		exit
	}

	fn told(&self, context: &mut Context<'_>, document: Option<Document>, exit: Exit) -> Exit {
		if !self.wants_json() {
			return exit;
		}
		let told = document.unwrap_or_else(|| {
			let message = "the run could not start, stderr has the cause";
			failure_document(&RunError::new(exit, message.to_owned()), Some(self.request))
		});
		printed(
			context,
			&format!("{document}\n", document = document_value(&told)),
			exit,
		)
	}

	const fn wants_json(&self) -> bool {
		matches!(
			self.request.run.output,
			Output::Json | Output::Plan { json: true }
		)
	}
}

fn folder_parent(context: &Context<'_>) -> PathBuf {
	context
		.env
		.tmpdir
		.clone()
		.unwrap_or_else(env::temp_dir)
		.join(format!("check-{uid}.tmp", uid = context.env.uid))
}

fn printed(context: &mut Context<'_>, text: &str, exit: Exit) -> Exit {
	match context.stdio.machine().out(text) {
		Ok(()) => exit,
		Err(_) => Exit::IoError,
	}
}

#[must_use]
pub fn run(
	host: &EngineHost<'_>,
	request: &RunRequest,
	argument_list: &[OsString],
	option: OutputOption,
	mut context: Context<'_>,
) -> Exit {
	let clock: Arc<dyn Clock> = Arc::new((context.clock)());
	Start {
		argument_list,
		clock: &clock,
		host,
		needs_setting: true,
		option,
		repair: if request.fix {
			RepairRule::Worktree
		} else {
			RepairRule::Never
		},
		request,
		stdin: &[],
	}
	.run(&mut context)
	.exit()
}
