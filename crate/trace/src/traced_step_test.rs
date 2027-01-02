use std::future::ready;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use capture::{Call, LocalFuture, Step, StepEnd};

use crate::{Changed, Part, PartStep, PartedEnd, TracedStep};

struct Echo;

impl TracedStep for Echo {
	fn run_in_parts<'run>(&'run self, step: PartStep<'run>) -> LocalFuture<'run, PartedEnd> {
		let directory = step.document_folder.map(Path::to_path_buf);
		Box::pin(ready(PartedEnd {
			changed_list: vec![Changed::Signal],
			end: StepEnd::Stopped,
			part_list: vec![Part {
				directory: directory.unwrap_or_default(),
				number: usize::from(step.start_rule.is_some()),
				..Part::default()
			}],
		}))
	}
}

#[test]
fn suite_asks_for_parts_without_the_engine() {
	let step = PartStep {
		document_folder: Some(Path::new("/document")),
		start_rule: Some(Arc::new(|_| true)),
		step: Step::new("a", Call::new("true", "/")),
	};
	assert!(format!("{step:?}").contains("/document"));
	let mut answer = pin!(Echo.run_in_parts(step));
	let mut context = Context::from_waker(Waker::noop());
	let Poll::Ready(found) = answer.as_mut().poll(&mut context) else {
		panic!("it waits")
	};
	assert_eq!(found.part_list[0].directory, Path::new("/document"));
	assert_eq!(found.part_list[0].number, 1);
	assert_eq!(found.changed_list, [Changed::Signal]);
	assert_eq!(found.end, StepEnd::Stopped);
}
