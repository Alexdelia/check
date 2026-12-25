use std::cell::Cell;
use std::fmt::{self, Debug, Formatter};

use capture::{LocalFuture, Step, StepEnd, StepRunner};
use rust::{TestEnd, TestReport};

use crate::plain::judged_like_plain;
use crate::sandbox::Sandbox;
use crate::system_step::SystemStep;

struct EditingStep<'edit> {
	edit: &'edit dyn Fn(),
	is_edited: Cell<bool>,
	label: &'static str,
	step: SystemStep,
}

impl Debug for EditingStep<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("EditingStep")
			.field("label", &self.label)
			.finish_non_exhaustive()
	}
}

impl StepRunner for EditingStep<'_> {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		let is_due = step.label == self.label && !self.is_edited.replace(true);
		if is_due {
			(self.edit)();
		}
		self.step.run(step)
	}
}

fn run_and_edit(sandbox: &Sandbox, label: &'static str, edit: &dyn Fn()) -> TestReport {
	let end = sandbox.run_with(&EditingStep {
		edit,
		is_edited: Cell::new(false),
		label,
		step: SystemStep::default(),
	});
	let TestEnd::Judged(report) = end else {
		panic!("{end:?}");
	};
	report
}

fn write_old(sandbox: &Sandbox, name: &str, old: &str, new: &str) {
	sandbox.replace(name, old, new);
	sandbox.touch_old(name);
}

#[test]
fn source_edited_during_the_tests_with_an_old_time_is_built_next() {
	let sandbox = Sandbox::without_coverage();
	let report = run_and_edit(&sandbox, "test", &|| {
		write_old(&sandbox, "part/src/lib.rs", "number * 2", "number * 3");
	});
	assert!(report.passed);
	assert_eq!(judged_like_plain(&sandbox).report().test_failed, 2);
}

#[test]
fn source_edited_before_the_build_with_an_old_time_and_put_back_is_built_next() {
	let sandbox = Sandbox::without_coverage();
	let report = run_and_edit(&sandbox, "build", &|| {
		write_old(&sandbox, "part/src/lib.rs", "number * 2", "number * 3");
	});
	assert!(!report.passed);
	write_old(&sandbox, "part/src/lib.rs", "number * 3", "number * 2");
	assert!(judged_like_plain(&sandbox).report().passed);
	write_old(&sandbox, "part/src/lib.rs", "number * 2", "number * 3");
	assert!(!judged_like_plain(&sandbox).report().passed);
}

#[test]
fn data_edited_during_the_tests_is_judged_again() {
	let sandbox = Sandbox::without_coverage();
	let report = run_and_edit(&sandbox, "test", &|| {
		sandbox.write("part/answer.snap", "42\n");
	});
	assert!(report.passed);
	assert!(report.text.contains("nothing is stored: part/answer.snap"));
	assert_eq!(judged_like_plain(&sandbox).report().binary_run, 3);
}
