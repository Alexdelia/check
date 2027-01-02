use finding::Severity;
use serde::Serialize;

pub(crate) const DOCUMENT_VERSION: u32 = 1;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct Document {
	pub base: Option<DocumentBase>,
	pub check: Vec<DocumentCheck>,
	pub config: Option<String>,
	pub duration_ms: u64,
	pub error: Option<DocumentError>,
	pub fixed: Vec<String>,
	pub passed: bool,
	pub run_dir: Option<String>,
	pub target: &'static str,
	pub touched: usize,
	pub version: u32,
	pub warning: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct DocumentBase {
	pub commit: String,
	pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct DocumentCheck {
	pub cached: bool,
	pub duration_ms: u64,
	pub finding: Vec<DocumentFinding>,
	pub log: Option<String>,
	pub message: Option<String>,
	pub name: String,
	pub reason: Option<String>,
	#[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
	pub ref_name: Option<String>,
	pub status: Status,
	pub unit: DocumentUnit,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct DocumentError {
	pub column: Option<u32>,
	pub help: Option<String>,
	pub line: Option<u32>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub log: Option<String>,
	pub message: String,
	pub path: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct DocumentFinding {
	pub code: Option<String>,
	pub column: Option<u32>,
	pub detail: Option<String>,
	pub line: Option<u32>,
	pub message: String,
	pub path: Option<String>,
	pub severity: Severity,
	pub touched: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct DocumentUnit {
	pub cached: usize,
	pub run: usize,
	pub total: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
	Broken,
	Failed,
	NotRun,
	Passed,
	Planned,
	Skipped,
	Waiting,
}
