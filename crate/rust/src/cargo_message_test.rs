use crate::cargo_message::{Artifact, CargoLog, ScriptRun, is_message};

const OUTPUT: &str = r#"wrapper: hello
{"reason":"compiler-artifact","package_id":"one-id","target":{"kind":["lib"],"src_path":"/w/one/src/lib.rs"},"filenames":["/t/libone.rlib"],"executable":null,"fresh":true}
{"reason":"compiler-artifact","package_id":"one-id","target":{"kind":["example"],"src_path":"/w/one/examples/show.rs"},"filenames":["/t/examples/show"],"executable":"/t/examples/show"}
{"reason":"compiler-artifact","package_id":"one-id","target":{"kind":["test"],"src_path":"/w/one/tests/run.rs"},"filenames":["/t/run-1"],"executable":"/t/run-1"}
{"reason":"build-script-executed","package_id":"one-id","out_dir":"/t/build/one/1/out"}
{"reason":"compiler-artifact","package_id":7}
{"reason":"build-finished","success":true}
{"rust-build-meta":{}}
"#;

fn artifact(example: Option<&str>, file: &str, source: &str) -> Artifact {
	Artifact {
		example: example.map(Into::into),
		file_list: vec![file.into()],
		package: "one-id".to_owned(),
		source: source.into(),
	}
}

#[test]
fn artifacts_and_script_runs_are_read_and_the_rest_is_skipped() {
	assert_eq!(
		CargoLog::read(OUTPUT.as_bytes()),
		CargoLog {
			artifact_list: vec![
				artifact(None, "/t/libone.rlib", "/w/one/src/lib.rs"),
				artifact(
					Some("/t/examples/show"),
					"/t/examples/show",
					"/w/one/examples/show.rs"
				),
				artifact(None, "/t/run-1", "/w/one/tests/run.rs"),
			],
			script_list: vec![ScriptRun {
				output_folder: "/t/build/one/1/out".into(),
				package: "one-id".to_owned(),
			}],
		}
	);
}

#[test]
fn listing_is_no_message() {
	assert!(is_message(br#"{"reason":"build-finished"}"#));
	assert!(!is_message(br#"{"rust-build-meta":{}}"#));
}
