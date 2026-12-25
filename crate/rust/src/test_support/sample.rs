use std::path::Path;

use capture::StepEnd;
use once::{Key, KeyEncoder};
use serde_json::json;

use super::ran_with;
use crate::binary_list::{BinaryList, TestBinary};

pub(crate) fn key(name: &str) -> Key {
	KeyEncoder::new(name, 1).key()
}

pub(crate) fn listing(root: &Path) -> String {
	r#"{"rust-build-meta":{"target-directory":"ROOT/target","build-directory":"ROOT/target",
"non-test-binaries":{"two-id":[{"name":"two","kind":"bin-exe","path":"debug/two","build-platform":"target"}]},
"platforms":{"host":{"platform":{"triple":"x86_64-unknown-linux-gnu","target-features":"unknown"},
"libdir":{"status":"available","path":"ROOT/toolchain/lib"}},"targets":[]}},
"rust-binaries":{
"one":{"binary-id":"one","binary-name":"one","package-id":"one-id","kind":"lib","binary-path":"ROOT/target/debug/one-1","build-platform":"target"},
"two::bin/two":{"binary-id":"two::bin/two","binary-name":"two","package-id":"two-id","kind":"bin","binary-path":"ROOT/target/debug/two-1","build-platform":"target"},
"two::run":{"binary-id":"two::run","binary-name":"run","package-id":"two-id","kind":"test","binary-path":"ROOT/target/debug/run-1","build-platform":"target"}}}"#
		.replace("ROOT", &root.to_string_lossy())
		.replace('\n', "")
}

pub(crate) fn metadata(root: &Path) -> String {
	r#"{"packages":[
{"id":"one-id","name":"one","source":null,"manifest_path":"ROOT/crate/one/Cargo.toml",
"dependencies":[{"name":"one","path":"ROOT/crate/one","kind":"dev"},{"name":"far","path":null}],
"targets":[{"kind":["lib"],"name":"one"},{"kind":["custom-build"],"name":"build-script-build"}]},
{"id":"two-id","name":"two-tool","source":null,"manifest_path":"ROOT/crate/two/Cargo.toml",
"dependencies":[{"name":"one","path":"ROOT/crate/one","kind":null}],
"targets":[{"kind":["bin"],"name":"two"},{"kind":["test"],"name":"run"}]},
{"id":"far-id","name":"far","source":"registry+https://example.com","manifest_path":"/registry/far/Cargo.toml",
"dependencies":[],"targets":[{"kind":["lib"],"name":"far"}]}],
"workspace_members":["one-id","two-id"],"workspace_root":"ROOT"}"#
		.replace("ROOT", &root.to_string_lossy())
}

pub(crate) fn sample_binary(id: &str) -> TestBinary {
	BinaryList::from_json(listing(Path::new("/project")).as_bytes())
		.unwrap()
		.test_list
		.into_iter()
		.find(|binary| binary.id == id)
		.unwrap()
}

pub(crate) fn test_log(package: &str, binary: &str, event_list: &[(&str, &str)]) -> String {
	let nextest = json!({"crate": package, "test_binary": binary, "kind": "lib"});
	let suite = json!({
		"type": "suite", "event": "started", "test_count": event_list.len(), "nextest": nextest,
	});
	let is_ignored = |event: &str| event == "ignored";
	let end = json!({
		"type": "suite", "event": "ok", "nextest": nextest,
		"ignored": event_list.iter().filter(|(event, _)| is_ignored(event)).count(),
	});
	let started = event_list
		.iter()
		.enumerate()
		.filter(|(_, (event, _))| !is_ignored(event))
		.fold(format!("{suite}\n"), |text, (number, (event, output))| {
			let test = json!({
				"type": "test", "event": event, "exec_time": 0.5_f64, "stdout": output,
				"name": format!("{package}::{binary}$t{number}"),
			});
			format!("{text}{test}\n")
		});
	format!("{started}{end}\n")
}

pub(crate) fn test_end(code: i32, log_list: &[String]) -> StepEnd {
	let log = log_list.concat();
	let count = log
		.lines()
		.filter(|line| line.contains(r#""type":"test""#))
		.count();
	ran_with(
		code,
		&log,
		&format!(
			"    Starting {count} tests across {size} binaries\n",
			size = log_list.len()
		),
	)
}
