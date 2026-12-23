use std::cell::RefCell;
use std::io::ErrorKind;
use std::task::{Context, Poll, Waker};

use crate::test_support::{CaptureStep, ScriptedCapture};
use crate::{Call, Captured, LocalFuture, Step, StepEnd, StepRunner as _};

fn ended(mut future: LocalFuture<'_, StepEnd>) -> StepEnd {
	match future
		.as_mut()
		.poll(&mut Context::from_waker(Waker::noop()))
	{
		Poll::Ready(end) => end,
		Poll::Pending => panic!("a scripted step is ready at once"),
	}
}

#[test]
fn watched_step_sees_each_line_and_returns_the_output() {
	let capture = ScriptedCapture::default().stdout(&["cargo", "list"], "one\ntwo");
	let line_list = RefCell::new(Vec::new());
	let watch = |line: &str| line_list.borrow_mut().push(line.to_owned());
	let step = Step::new("list", Call::new("cargo", "/").argument("list")).watched(&watch);
	assert!(format!("{step:?}").contains("list"));
	let end = ended(CaptureStep(&capture).run(step));
	assert_eq!(
		end,
		StepEnd::Ran(Captured {
			code: Some(0_i32),
			stderr: Vec::new(),
			stdout: b"one\ntwo".to_vec(),
		})
	);
	assert_eq!(*line_list.borrow(), ["one", "two"]);
}

#[test]
fn step_without_a_verdict_says_why() {
	let capture = ScriptedCapture::default()
		.failure(&["slow"], ErrorKind::TimedOut)
		.failure(&["stopped"], ErrorKind::Interrupted);
	let runner = CaptureStep(&capture);
	let end = |program: &str| ended(runner.run(Step::new("run", Call::new(program, "/"))));
	assert_eq!(end("slow"), StepEnd::TimedOut(Captured::default()));
	assert_eq!(end("stopped"), StepEnd::Stopped);
	assert!(matches!(end("missing"), StepEnd::NotStarted(_)));
}
