use std::cell::RefCell;

use capture::LocalFuture;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

use crate::selection::Choice;
use crate::storage::{Storage, Stored};
use crate::test_event::{LineEnd, TestGroup, TestLog};
use crate::{EndedTest, TestRequest};

const PART_SIZE: usize = 64;

type Arrival<'run> = &'run Choice<'run>;

pub(crate) struct BinaryFlow<'run> {
	pub arrival: UnboundedSender<Arrival<'run>>,
	pub ended: &'run dyn Fn(EndedTest),
	pub is_stopped: &'run dyn Fn() -> bool,
	pub log: RefCell<TestLog>,
	pub selected_list: &'run [Arrival<'run>],
}

impl<'run> BinaryFlow<'run> {
	pub(crate) fn add_line(&self, line: &str) {
		if (self.is_stopped)() {
			return;
		}
		let mut log = self.log.borrow_mut();
		let name = match log.add_line(line) {
			Some(LineEnd::Suite(name)) => name,
			Some(LineEnd::Test(test)) => return (self.ended)(test),
			None => return,
		};
		let choice_list: Vec<Arrival<'run>> = self
			.selected_list
			.iter()
			.copied()
			.filter(|choice| choice.binary.group() == name)
			.collect();
		let has_passed = log.group(&name).is_some_and(|group| {
			group.expected_map.len() == choice_list.len() && group.passed_whole()
		});
		if has_passed {
			for choice in choice_list {
				let _: Option<()> = self.arrival.unbounded_send(choice).ok();
			}
		}
	}

	pub(crate) fn close(&self) {
		self.arrival.close_channel();
	}

	pub(crate) fn expected(&self) -> Option<u64> {
		let log = self.log.borrow();
		let started: usize = log
			.group_list()
			.map(|named| named.1.expected_map.len())
			.sum();
		(started == self.selected_list.len()).then(|| {
			log.sum(TestGroup::expected)
				.saturating_sub(log.sum(TestGroup::ignored))
		})
	}

	pub(crate) fn new(
		selected_list: &'run [Arrival<'run>],
		request: &'run TestRequest<'run>,
	) -> (Self, UnboundedReceiver<Arrival<'run>>) {
		let (arrival, arrived) = unbounded();
		let flow = Self {
			arrival,
			ended: request.ended,
			is_stopped: request.is_stopped,
			log: RefCell::default(),
			selected_list,
		};
		(flow, arrived)
	}

	pub(crate) fn sum(&self, count: fn(&TestGroup) -> u64) -> u64 {
		self.log.borrow().sum(count)
	}
}

pub(crate) fn stored_as_they_end<'call, 'run>(
	storage: &'call Storage<'call>,
	arrived: UnboundedReceiver<Arrival<'run>>,
) -> LocalFuture<'call, Stored>
where
	'run: 'call,
{
	Box::pin(async move {
		let mut stored = Stored::default();
		let mut arrived_list = arrived.ready_chunks(PART_SIZE);
		while let Some(choice_list) = arrived_list.next().await {
			if let Ok(part) = storage.stored(&choice_list, &stored).await {
				stored = part;
			}
		}
		stored
	})
}
