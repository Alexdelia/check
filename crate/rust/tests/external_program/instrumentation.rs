use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::ready;

use capture::{Call, Capture as _, LocalFuture, Step, StepEnd, StepRunner, System};

use crate::program::run;
use crate::sandbox::Sandbox;

#[derive(Debug, Default)]
struct BuildCall(RefCell<Option<Call>>);

impl StepRunner for BuildCall {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		let end = if step.label == "build" {
			drop(self.0.borrow_mut().replace(step.call));
			StepEnd::Stopped
		} else {
			StepEnd::Ran(System.run(&step.call).unwrap())
		};
		Box::pin(ready(end))
	}
}

fn normal(name: &str, value: &str) -> String {
	if name.ends_with("CRATE_NAMES") {
		let mut name_list: Vec<&str> = value.split(',').collect();
		name_list.sort_unstable();
		name_list.dedup();
		name_list.join(",")
	} else {
		value.to_owned()
	}
}

#[test]
fn variables_are_those_of_cargo_llvm_cov() {
	let sandbox = Sandbox::new();
	let output = run(
		"cargo",
		&["llvm-cov", "show-env"],
		&sandbox.root(),
		&sandbox.env_list(),
	);
	let theirs: BTreeMap<String, String> = String::from_utf8(output.stdout)
		.unwrap()
		.lines()
		.filter_map(|line| line.split_once('='))
		.map(|(name, value)| {
			let plain = value.trim_matches('\'').trim_matches('"');
			(name.to_owned(), normal(name, plain))
		})
		.filter(|(name, _)| name.contains("RUSTC_WRAPPER"))
		.collect();
	let step = BuildCall::default();
	assert_eq!(
		sandbox.run_with(&step),
		rust::TestEnd::Stopped(rust::UnfinishedTest::default())
	);
	let call = step.0.into_inner().unwrap();
	let ours: BTreeMap<String, String> = call
		.env_list()
		.iter()
		.filter_map(|setting| {
			let name = setting.name.to_string_lossy().into_owned();
			let value = setting.value.as_ref()?.to_string_lossy().into_owned();
			theirs
				.contains_key(&name)
				.then(|| (name.clone(), normal(&name, &value)))
		})
		.collect();
	assert!(theirs.len() >= 3, "{theirs:#?}");
	assert_eq!(ours, theirs);
}
