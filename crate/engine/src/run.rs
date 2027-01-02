use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;

use app::{Context, Exit, fail_with_help};
use clock::Clock;
use plan::{CheckChoice, PlanState, SkipReason};
use setting::{FILE_NAME, Stage};
use ui::OutputOption;
use workspace::Target;

use crate::absent_tool::absent_tool_text;
use crate::branch_guard::protected_error;
use crate::fix_pass::RepairRule;
use crate::opened::{Opened, Opening, ProjectSource};
use crate::pinned::PinnedRun;
use crate::plan_view::plan_text;
use crate::ref_name::RefName;
use crate::report_document::{DocumentSource, document_value, failure_document};
use crate::report_session::ReportSession;
use crate::run_error::RunError;
use crate::run_hint::RunHint;
use crate::session_part::SessionPart;
use crate::tracing::planned_refusal;
use crate::{EngineHost, Output, RunRequest};

const NOTHING_FORMATS: &str = "nothing formats: no check has format\n";

pub(crate) struct Start<'run> {
	pub argument_list: &'run [OsString],
	pub clock: &'run Arc<dyn Clock>,
	pub guards_index: bool,
	pub host: &'run EngineHost<'run>,
	pub needs_setting: bool,
	pub option: OutputOption,
	pub protects_branch: bool,
	pub ref_name: RefName<'run>,
	pub repair: RepairRule,
	pub request: &'run RunRequest,
	pub stdin: &'run [u8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StartEnd {
	Pinned(Exit),
	Ran(Exit),
}

impl<'run> Start<'run> {
	fn has_nothing_to_say(&self, opened: &Opened) -> bool {
		self.request.option.stage == Stage::Message
			&& opened.check_list.iter().all(|planned| {
				matches!(
					planned.state,
					PlanState::Skipped(SkipReason::NoFile | SkipReason::Untouched)
				)
			})
	}

	fn is_without_check(&self, opened: &Opened) -> bool {
		!self.needs_setting && opened.workspace.project.check_list.is_empty()
	}

	fn is_without_format(&self, opened: &Opened) -> bool {
		self.request.option.choice == CheckChoice::Format
			&& !self.wants_json()
			&& opened.check_list.is_empty()
	}

	pub(crate) fn opened(&self, context: &mut Context<'_>) -> Result<SessionPart<'run>, StartEnd> {
		let source = ProjectSource::new(self.host, Arc::clone(self.clock), context.runtime);
		let opening = self.opening(context, &source);
		if let Some(interrupt) = source.interrupt() {
			let exit = Exit::signaled(interrupt.number());
			let error = RunError::new(exit, "interrupted while the dev shell was built".to_owned());
			return Err(StartEnd::Ran(self.refused(context, &error)));
		}
		match opening {
			Err(error) => Err(StartEnd::Ran(self.refused(context, &error))),
			Ok(Opening::Pinned(found)) => {
				let pinned = PinnedRun {
					argument_list: self.argument_list,
					host: self.host,
					opening: &found,
					stdin: self.stdin,
				};
				Err(StartEnd::Pinned(
					pinned
						.run(context.stdio)
						.unwrap_or_else(|error| self.refused(context, &error)),
				))
			}
			Ok(Opening::Ready(opened)) if let Some(error) = self.protected_error(&opened) => {
				Err(StartEnd::Ran(self.refused(context, &error)))
			}
			Ok(Opening::Ready(opened)) if self.is_without_format(&opened) => Err(StartEnd::Ran({
				let _: Option<()> = context.stdio.machine().err(NOTHING_FORMATS).ok();
				Exit::Ok
			})),
			Ok(Opening::Ready(opened)) if self.is_without_check(&opened) => Err(StartEnd::Ran(
				self.refused(context, &without_check(&opened)),
			)),
			Ok(Opening::Ready(opened)) if self.has_nothing_to_say(&opened) => {
				Err(StartEnd::Ran(Exit::Ok))
			}
			Ok(Opening::Ready(opened)) => Ok(SessionPart {
				opened: *opened,
				ref_name: self.ref_name,
				request: self.request,
				source,
			}),
		}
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
		let warning_list: Vec<String> = opened
			.warning_list
			.iter()
			.cloned()
			.chain(planned_refusal(&opened.check_list))
			.collect();
		let text = if is_json {
			let document = DocumentSource {
				duration: self.host.started.saturating_add(self.clock.elapsed()),
				end_map: &BTreeMap::new(),
				error: None,
				exit: Exit::Ok,
				fixed_list: &[],
				opened,
				ref_name: RefName::default(),
				run_dir: None,
				shell_log: None,
				warning_list: warning_list
					.into_iter()
					.chain(absent_tool_text(opened))
					.collect(),
			}
			.document();
			format!("{document}\n", document = document_value(&document))
		} else {
			let hint = RunHint {
				opened,
				request: self.request,
			};
			plan_text(hint, &warning_list)
		};
		printed(context, &text, Exit::Ok)
	}

	fn protected_error(&self, opened: &Opened) -> Option<RunError> {
		self.protects_branch
			.then(|| protected_error(&opened.workspace))
			.flatten()
	}

	pub(crate) fn refused(&self, context: &mut Context<'_>, error: &RunError) -> Exit {
		if error.is_missing_setting && !self.needs_setting {
			if self.request.option.stage != Stage::Message {
				let place = self
					.ref_name
					.0
					.map_or_else(String::new, |name| format!(" in {name}"));
				let file = self
					.request
					.open
					.setting
					.typed
					.as_deref()
					.unwrap_or_else(|| Path::new(FILE_NAME))
					.display();
				let text = format!("check: no {file}{place}, nothing to do\n");
				let _: Option<()> = context.stdio.machine().err(&text).ok();
			}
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
		let told = RunError {
			message: self.ref_name.named(&error.message),
			..error.clone()
		};
		let exit = fail_with_help(context.stdio, mode, &told.notice(), error.exit);
		if let Some(text) = error.detail_text() {
			let _: Option<()> = context.stdio.machine().err(&text).ok();
		}
		exit
	}

	pub(crate) fn run(&self, context: &mut Context<'_>) -> Exit {
		match self.opened(context) {
			Err(StartEnd::Pinned(exit) | StartEnd::Ran(exit)) => exit,
			Ok(part) => match self.request.run.output {
				Output::Plan { json } => self.planned(context, &part.opened, json),
				Output::Json | Output::Report => ReportSession {
					part_list: vec![part],
					start: self,
				}
				.run(context),
			},
		}
	}

	pub(crate) const fn wants_json(&self) -> bool {
		matches!(
			self.request.run.output,
			Output::Json | Output::Plan { json: true }
		)
	}
}

pub(crate) fn printed(context: &mut Context<'_>, text: &str, exit: Exit) -> Exit {
	match context.stdio.machine().out(text) {
		Ok(()) => exit,
		Err(_) => Exit::IoError,
	}
}

fn without_check(opened: &Opened) -> RunError {
	let file = opened.workspace.setting.path.display();
	let message = if opened.disabled_list.is_empty() {
		format!("{file} lists no check, nothing would be judged")
	} else {
		format!("{file} turns every check off, nothing would be judged")
	};
	RunError {
		help: Some("list a check in it, or stop using check here: check hook uninstall".to_owned()),
		..RunError::new(Exit::Config, message)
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
		guards_index: false,
		host,
		needs_setting: true,
		option,
		protects_branch: false,
		ref_name: RefName::default(),
		repair: if request.fix {
			RepairRule::Worktree
		} else {
			RepairRule::Never
		},
		request,
		stdin: &[],
	}
	.run(&mut context)
}
