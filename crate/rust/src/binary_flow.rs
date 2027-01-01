use std::cell::RefCell;

use capture::LocalFuture;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

use crate::selection::Choice;
use crate::storage::{Storage, Stored};
use crate::test_event::{TestGroup, TestLog};

const PART_SIZE: usize = 64;

type Arrival<'run> = &'run Choice<'run>;

pub(crate) struct BinaryFlow<'run> {
	pub arrival: UnboundedSender<Arrival<'run>>,
	pub log: RefCell<TestLog>,
	pub selected_list: &'run [Arrival<'run>],
}

impl<'run> BinaryFlow<'run> {
	pub(crate) fn add_line(&self, line: &str) {
		let mut log = self.log.borrow_mut();
		let Some(name) = log.add_line(line) else {
			return;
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

	pub(crate) fn new(
		selected_list: &'run [Arrival<'run>],
	) -> (Self, UnboundedReceiver<Arrival<'run>>) {
		let (arrival, arrived) = unbounded();
		let flow = Self {
			arrival,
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
