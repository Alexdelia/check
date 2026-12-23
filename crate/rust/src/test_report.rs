use std::path::PathBuf;

use finding::Finding;

use crate::CoverageReport;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TestReport {
	pub binary_run: usize,
	pub binary_total: usize,
	pub coverage: Option<CoverageReport>,
	pub finding_list: Vec<Finding>,
	pub ignored_input_list: Vec<PathBuf>,
	pub passed: bool,
	pub test_failed: u64,
	pub test_passed: u64,
	pub test_skipped: u64,
	pub text: String,
}
