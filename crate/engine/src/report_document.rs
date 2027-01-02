use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use app::Exit;
use finding::Finding;
use plan::{PlanState, PlannedCheck, Scope};
use serde_json::Value;
use workspace::{BaseTree, Target};

use crate::RunRequest;
use crate::check_end::{CheckEnd, Origin, Verdict};
use crate::disabled_row::DISABLED;
use crate::document::{
	DOCUMENT_VERSION, Document, DocumentBase, DocumentCheck, DocumentError, DocumentFinding,
	DocumentUnit, Status,
};
use crate::opened::Opened;
use crate::ref_name::RefName;
use crate::row_end::{is_touched, skip_text};
use crate::run_error::RunError;
use crate::shell_row::shell_error;

pub(crate) struct DocumentSource<'run> {
	pub duration: Duration,
	pub end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	pub error: Option<DocumentError>,
	pub exit: Exit,
	pub fixed_list: &'run [PathBuf],
	pub opened: &'run Opened,
	pub ref_name: RefName<'run>,
	pub run_dir: Option<&'run Path>,
	pub shell_log: Option<PathBuf>,
	pub warning_list: Vec<String>,
}

impl DocumentSource<'_> {
	fn disabled_check(&self, name: &str) -> DocumentCheck {
		DocumentCheck {
			cached: false,
			duration_ms: 0,
			finding: Vec::new(),
			log: None,
			message: None,
			name: name.to_owned(),
			reason: Some(DISABLED.to_owned()),
			ref_name: self.ref_name.0.map(ToOwned::to_owned),
			status: Status::Skipped,
			unit: DocumentUnit::default(),
		}
	}

	pub(crate) fn document(&self) -> Document {
		let workspace = &self.opened.workspace;
		Document {
			base: workspace.base.as_ref().map(document_base),
			check: self
				.opened
				.check_list
				.iter()
				.map(|planned| self.document_check(planned))
				.chain(
					self.opened
						.disabled_list
						.iter()
						.map(|name| self.disabled_check(name)),
				)
				.collect(),
			config: Some(text_of(&workspace.setting.path)),
			duration_ms: millisecond(self.duration),
			error: self
				.error
				.clone()
				.or_else(|| self.shell_failure())
				.or_else(|| self.missing_failure()),
			fixed: self.fixed_list.iter().map(|path| text_of(path)).collect(),
			passed: self.exit == Exit::Ok && self.error.is_none(),
			run_dir: self.run_dir.map(text_of),
			target: target_name(&workspace.target),
			touched: self.opened.scope.touched_set.len(),
			version: DOCUMENT_VERSION,
			warning: self.warning_list.clone(),
		}
	}

	fn document_check(&self, planned: &PlannedCheck) -> DocumentCheck {
		let found = self.end_map.get(&planned.check.name).map(Rc::as_ref);
		DocumentCheck {
			cached: found.is_some_and(|end| {
				end.origin != Origin::Run
					&& !matches!(end.verdict, Verdict::Cut | Verdict::NotRun(_))
			}),
			duration_ms: millisecond(found.map_or(Duration::ZERO, |end| end.duration)),
			finding: found
				.into_iter()
				.flat_map(|end| &end.finding_list)
				.map(|finding| document_finding(finding, &self.opened.scope))
				.collect(),
			log: found.and_then(|end| end.log.as_deref()).map(text_of),
			message: found.and_then(message_of),
			name: planned.check.name.clone(),
			reason: reason_of(planned, found),
			ref_name: self.ref_name.0.map(ToOwned::to_owned),
			status: status_of(planned, found),
			unit: unit_of(planned),
		}
	}

	fn missing_failure(&self) -> Option<DocumentError> {
		if self.exit != Exit::Unavailable {
			return None;
		}
		self.end_map.values().find_map(|end| match &end.verdict {
			Verdict::Broken(breakage) if end.is_missing_program() => Some(DocumentError {
				help: breakage.help.clone(),
				message: breakage.message.clone(),
				..DocumentError::default()
			}),
			Verdict::Broken(_)
			| Verdict::Cut
			| Verdict::Failed
			| Verdict::NotRun(_)
			| Verdict::Passed
			| Verdict::Skipped(_) => None,
		})
	}

	fn shell_failure(&self) -> Option<DocumentError> {
		shell_error(&self.opened.workspace).map(|error| DocumentError {
			log: self.shell_log.as_deref().map(text_of),
			..document_error(&RunError::from(error))
		})
	}
}

fn document_base(base: &BaseTree) -> DocumentBase {
	DocumentBase {
		commit: base.commit.to_string(),
		name: base.name.clone(),
	}
}

pub(crate) fn document_error(error: &RunError) -> DocumentError {
	DocumentError {
		column: error.column,
		help: error.help.clone(),
		line: error.line,
		log: error
			.cause
			.as_ref()
			.and_then(|cause| cause.log.as_deref())
			.map(text_of),
		message: error.message.clone(),
		path: error.path.clone(),
	}
}

fn document_finding(finding: &Finding, scope: &Scope) -> DocumentFinding {
	DocumentFinding {
		code: finding.code.clone(),
		column: finding.column,
		detail: finding.detail.clone(),
		line: finding.line,
		message: finding.message.clone(),
		path: finding.path.as_deref().map(text_of),
		severity: finding.severity,
		touched: is_touched(scope, finding),
	}
}

pub(crate) fn document_value(document: &Document) -> Value {
	serde_json::to_value(document).unwrap_or(Value::Null)
}

pub(crate) fn failure_document(error: &RunError, request: Option<&RunRequest>) -> Document {
	Document {
		base: None,
		check: Vec::new(),
		config: None,
		duration_ms: 0,
		error: Some(document_error(error)),
		fixed: Vec::new(),
		passed: false,
		run_dir: None,
		target: request.map_or("worktree", |known| target_name(&known.open.target)),
		touched: 0,
		version: DOCUMENT_VERSION,
		warning: Vec::new(),
	}
}

pub(crate) fn joined_document(document_list: Vec<Document>) -> Option<Document> {
	document_list.into_iter().reduce(|known, next| Document {
		check: [known.check, next.check].concat(),
		duration_ms: next.duration_ms,
		error: known.error.or(next.error),
		fixed: [known.fixed, next.fixed].concat(),
		passed: known.passed && next.passed,
		touched: known.touched.saturating_add(next.touched),
		warning: [known.warning, next.warning].concat(),
		..known
	})
}

fn message_of(end: &CheckEnd) -> Option<String> {
	match &end.verdict {
		Verdict::Broken(breakage) => Some(breakage.message.clone()),
		Verdict::Cut
		| Verdict::Failed
		| Verdict::NotRun(_)
		| Verdict::Passed
		| Verdict::Skipped(_) => None,
	}
}

fn millisecond(duration: Duration) -> u64 {
	u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn reason_of(planned: &PlannedCheck, found: Option<&CheckEnd>) -> Option<String> {
	if let Some(Verdict::NotRun(reason)) = found.map(|end| &end.verdict) {
		return Some(reason.clone());
	}
	match &planned.state {
		PlanState::Blocked(_) => None,
		PlanState::Ready(ready) => ready.reason.as_ref().map(ToString::to_string),
		PlanState::Skipped(reason) => Some(skip_text(*reason).to_owned()),
	}
}

fn status_of(planned: &PlannedCheck, found: Option<&CheckEnd>) -> Status {
	match found.map(|end| &end.verdict) {
		Some(Verdict::Broken(_)) => Status::Broken,
		Some(Verdict::Cut) => Status::Waiting,
		Some(Verdict::Failed) => Status::Failed,
		Some(Verdict::NotRun(_)) => Status::NotRun,
		Some(Verdict::Passed) => Status::Passed,
		Some(Verdict::Skipped(_)) => Status::Skipped,
		None if matches!(planned.state, PlanState::Blocked(_)) => Status::Broken,
		None => Status::Planned,
	}
}

const fn target_name(target: &Target) -> &'static str {
	match target {
		Target::Commit(_) => "commit",
		Target::Index(_) => "index",
		Target::Message(_) => "message",
		Target::Worktree => "worktree",
	}
}

fn text_of(path: &Path) -> String {
	path.display().to_string()
}

fn unit_of(planned: &PlannedCheck) -> DocumentUnit {
	match &planned.state {
		PlanState::Blocked(_) | PlanState::Skipped(_) => DocumentUnit::default(),
		PlanState::Ready(ready) => DocumentUnit {
			cached: ready
				.passed_list
				.len()
				.saturating_add(ready.failed_list.len()),
			run: ready.run_list.len(),
			total: ready.unit_count(),
		},
	}
}
