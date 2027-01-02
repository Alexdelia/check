use std::cell::Cell;
use std::path::Path;

use capture::LocalFuture;
use finding::Finding;
use futures::FutureExt as _;
use futures::future::join;

use crate::check_end::Verdict;
use crate::prepare_step::{PrepareEnd, PrepareShare, PrepareStep};

struct Counted {
	count: Cell<u32>,
	end: PrepareEnd,
	place: &'static str,
}

impl Counted {
	fn new(end: PrepareEnd, place: &'static str) -> Self {
		Self {
			count: Cell::new(0),
			end,
			place,
		}
	}
}

impl PrepareStep for Counted {
	fn name(&self) -> &'static str {
		"step"
	}

	fn performed(&self) -> LocalFuture<'_, PrepareEnd> {
		Box::pin(async {
			self.count.set(self.count.get().saturating_add(1));
			self.end.clone()
		})
	}

	fn place(&self) -> &Path {
		Path::new(self.place)
	}
}

#[test]
fn step_runs_once_per_place() {
	let share = PrepareShare::default();
	let one = Counted::new(PrepareEnd::Ready, "one");
	let other = Counted::new(PrepareEnd::Left, "other");

	assert_eq!(share.known("step", Path::new("one")), None);
	let both = join(share.ended(&one), share.ended(&one)).now_or_never();
	assert_eq!(both, Some((PrepareEnd::Ready, PrepareEnd::Ready)));
	assert_eq!(share.ended(&other).now_or_never(), Some(PrepareEnd::Left));
	assert_eq!((one.count.get(), other.count.get()), (1, 1));
	assert_eq!(
		share.known("step", Path::new("one")),
		Some(PrepareEnd::Ready)
	);
}

#[test]
fn finding_of_the_step_is_told_by_1_check_only() {
	let share = PrepareShare::default();
	let end = PrepareEnd::Failed(Finding::error("behind"), "old".to_owned());
	let step = Counted::new(end.clone(), "one");
	let first = share.refusal(&step, &end).unwrap();
	let second = share.refusal(&step, &end).unwrap();

	assert_eq!(first.verdict, Verdict::Failed);
	assert_eq!(first.finding_list.len(), 1);
	assert_eq!(second.verdict, Verdict::NotRun("old".to_owned()));
	assert!(!second.is_unprepared);
}

#[test]
fn refused_step_makes_every_check_wait_for_another_day() {
	let share = PrepareShare::default();
	let end = PrepareEnd::Refused("no crates".to_owned());
	let step = Counted::new(end.clone(), "one");
	let refused = share.refusal(&step, &end).unwrap();

	assert_eq!(refused.verdict, Verdict::NotRun("no crates".to_owned()));
	assert!(refused.is_unprepared);
	assert!(share.refusal(&step, &PrepareEnd::Ready).is_none());
}
