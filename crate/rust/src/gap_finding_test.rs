use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::coverage_export::CoverageExport;
use crate::coverage_gap::gap_list;
use crate::failure_finding::ProjectFolder;
use crate::gap_finding::gap_finding_list;
use crate::{CoverageCount, CoverageFloor, CoverageReport};

const REGION: &str = "2:9 not covered: `first` line 2";

const WHOLE: &str = "6:1 not covered: `second` lines 6-8";

const FULL: CoverageCount = CoverageCount {
	covered: 1,
	total: 1,
};
const HALF: CoverageCount = CoverageCount {
	covered: 1,
	total: 2,
};
const SOURCE: &str =
	"pub fn first() {\n\tif a() { b() }\n\tc();\n}\n\npub fn second() {\n\td()\n}\n";

fn message_list(source: Option<&str>, report: CoverageReport) -> Vec<String> {
	let folder = TempDir::new().unwrap();
	if let Some(text) = source {
		fs::write(folder.path().join("a.rs"), text).unwrap();
	}
	let json = r#"{"data":[{"files":[{"filename":"PATH"}],"functions":[
	{"filenames":["PATH"],"regions":[[1,1,4,2,1,0,0,0],[2,9,2,16,0,0,0,0],[3,2,3,5,1,0,0,0]]},
	{"filenames":["PATH"],"regions":[[6,1,8,2,0,0,0,0]]}],
	"totals":{"functions":{"count":1,"covered":1},"lines":{"count":1,"covered":1},"regions":{"count":1,"covered":1}}}]}"#
		.replace("PATH", &folder.path().join("a.rs").to_string_lossy());
	let export: CoverageExport = serde_json::from_str(&json).unwrap();
	gap_finding_list(
		&report,
		&gap_list(&export.data[0]),
		ProjectFolder {
			root: folder.path(),
			workspace: folder.path(),
		},
	)
	.into_iter()
	.map(|finding| {
		assert_eq!(finding.path.as_deref(), Some(Path::new("a.rs")));
		format!(
			"{line}:{column} {message}",
			column = finding.column.unwrap(),
			line = finding.line.unwrap(),
			message = finding.message
		)
	})
	.collect()
}

fn report(function: CoverageCount, line: CoverageCount, region: CoverageCount) -> CoverageReport {
	CoverageReport {
		floor: CoverageFloor {
			function: 100.0,
			line: 100.0,
			region: 100.0,
		},
		function,
		line,
		region,
	}
}

#[test]
fn only_gaps_that_can_raise_the_missed_metric_are_told() {
	for (missed, expected) in [
		(report(FULL, FULL, HALF), vec![REGION, WHOLE]),
		(report(FULL, HALF, FULL), vec![WHOLE]),
		(report(HALF, FULL, FULL), vec![WHOLE]),
		(report(FULL, FULL, FULL), vec![]),
	] {
		assert_eq!(message_list(Some(SOURCE), missed), expected);
	}
}

#[test]
fn unreadable_source_only_costs_the_function_name() {
	assert_eq!(
		message_list(None, report(FULL, HALF, FULL)),
		["2:9 not covered: line 2", "6:1 not covered: lines 6-8"]
	);
}
