use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use app::Exit;
use finding::Finding;
use plan::{PlanState, PlannedCheck, Scope};
use serde_json::Value;
use workspace::{BaseTree, Target, Workspace};

use crate::RunRequest;
use crate::check_end::{CheckEnd, Origin, Verdict};
use crate::document::{
	DOCUMENT_VERSION, Document, DocumentBase, DocumentCheck, DocumentError, DocumentFinding,
	DocumentUnit, Status,
};
use crate::opened::Opened;
use crate::row_end::{is_touched, skip_text};
use crate::run_error::RunError;
use crate::run_outcome::shell_error;

pub(crate) struct DocumentSource<'run> {
	pub duration: Duration,
	pub end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	pub error: Option<DocumentError>,
	pub exit: Exit,
	pub fixed_list: &'run [PathBuf],
	pub opened: &'run Opened,
	pub run_dir: Option<&'run Path>,
	pub warning_list: Vec<String>,
}

impl DocumentSource<'_> {
	pub(crate) fn document(&self) -> Document {
		let workspace = &self.opened.workspace;
		Document {
			base: workspace.base.as_ref().map(document_base),
			check: self
				.opened
				.check_list
				.iter()
				.map(|planned| self.document_check(planned))
				.collect(),
			duration_ms: millisecond(self.duration),
			error: self
				.error
				.clone()
				.or_else(|| shell_failure(workspace))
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
				end.origin != Origin::Run && !matches!(end.verdict, Verdict::NotRun(_))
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
			| Verdict::Failed
			| Verdict::NotRun(_)
			| Verdict::Passed
			| Verdict::Skipped(_) => None,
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

fn message_of(end: &CheckEnd) -> Option<String> {
	match &end.verdict {
		Verdict::Broken(breakage) => Some(breakage.message.clone()),
		Verdict::Failed | Verdict::NotRun(_) | Verdict::Passed | Verdict::Skipped(_) => None,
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

fn shell_failure(workspace: &Workspace) -> Option<DocumentError> {
	shell_error(workspace).map(|error| document_error(&RunError::from(error)))
}

fn status_of(planned: &PlannedCheck, found: Option<&CheckEnd>) -> Status {
	match found.map(|end| &end.verdict) {
		Some(Verdict::Broken(_)) => Status::Broken,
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
			cached: ready.passed_count.saturating_add(ready.failed_list.len()),
			run: ready.run_list.len(),
			total: ready.unit_count(),
		},
	}
}
