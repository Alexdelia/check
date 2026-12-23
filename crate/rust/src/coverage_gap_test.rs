use crate::coverage_export::CoverageExport;
use crate::coverage_gap::gap_list;

fn found(function_list: &str) -> Vec<String> {
	let json = format!(
		r#"{{"data":[{{"files":[{{"filename":"/w/src/a.rs"}}],"functions":[{function_list}],
		"totals":{{"functions":{{"count":1,"covered":1}},"lines":{{"count":1,"covered":1}},"regions":{{"count":1,"covered":1}}}}}}]}}"#
	);
	let export: CoverageExport = serde_json::from_str(&json).unwrap();
	gap_list(&export.data[0])
		.into_iter()
		.map(|gap| {
			format!(
				"{path}:{start}:{column}-{end}{shared}{whole}",
				column = gap.start.column(),
				end = gap.end.line(),
				path = gap.path.display(),
				shared = if gap.is_shared { " shared" } else { "" },
				start = gap.start.line(),
				whole = if gap.is_whole_function { " whole" } else { "" },
			)
		})
		.collect()
}

fn function(path: &str, region_list: &str) -> String {
	format!(r#"{{"filenames":["{path}"],"regions":[{region_list}]}}"#)
}

#[test]
fn neighbours_of_a_function_are_1_gap() {
	assert_eq!(
		found(&function(
			"/w/src/a.rs",
			"[1,1,9,2,1,0,0,0],[2,5,2,9,0,0,0,0],[3,5,4,9,0,0,0,0],[6,3,6,4,0,0,0,0],[7,1,7,2,0,0,0,3]"
		)),
		["/w/src/a.rs:2:5-4", "/w/src/a.rs:6:3-6"]
	);
}

#[test]
fn gaps_of_2_functions_are_never_joined() {
	let first = function("/w/src/a.rs", "[1,1,1,9,0,0,0,0]");
	let second = function("/w/src/a.rs", "[2,1,2,9,0,0,0,0]");
	assert_eq!(
		found(&format!("{second},{first}")),
		["/w/src/a.rs:1:1-1 whole", "/w/src/a.rs:2:1-2 whole"]
	);
}

#[test]
fn best_instantiation_counts_and_the_others_only_explain() {
	let first = function(
		"/w/src/a.rs",
		"[1,1,9,2,1,0,0,0],[2,1,2,9,1,0,0,0],[5,1,5,9,0,0,0,0]",
	);
	let second = function(
		"/w/src/a.rs",
		"[1,1,9,2,1,0,0,0],[2,1,2,9,0,0,0,0],[5,1,5,9,1,0,0,0]",
	);
	let unused = function(
		"/w/src/a.rs",
		"[1,1,9,2,0,0,0,0],[2,1,2,9,0,0,0,0],[5,1,5,9,0,0,0,0]",
	);
	assert_eq!(found(&first), ["/w/src/a.rs:5:1-5"]);
	assert_eq!(found(&format!("{unused},{first}")), ["/w/src/a.rs:5:1-5"]);
	assert_eq!(found(&format!("{first},{second}")).len(), 1);
	assert!(found(&format!("{first},{second}"))[0].ends_with(" shared"));
}

#[test]
fn filtered_file_and_empty_function_have_no_gap() {
	assert_eq!(
		found(&function("/w/tests/a.rs", "[1,1,1,9,0,0,0,0]")),
		[""; 0]
	);
	assert_eq!(found(&function("/w/src/a.rs", "")), [""; 0]);
	assert_eq!(
		found(r#"{"filenames":[],"regions":[[1,1,1,9,0,0,0,0]]}"#),
		[""; 0]
	);
}
