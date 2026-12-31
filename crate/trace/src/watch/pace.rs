use listener::Listener;

const CALM: u32 = 16;
const STEP_OF_A_CROWD: u32 = 2;

#[derive(Debug)]
pub(crate) struct Pace {
	calm: u32,
	is_together: bool,
	last: Option<u32>,
}

impl Pace {
	pub(crate) fn follow(&mut self, thread: u32, listener: &Listener) {
		if let Some(is_together) = self.next(thread) {
			let _: Option<()> = listener.wake_on_the_same_processor(is_together).ok();
		}
	}

	pub(crate) const fn new() -> Self {
		Self {
			calm: CALM,
			is_together: false,
			last: None,
		}
	}

	pub(crate) fn next(&mut self, thread: u32) -> Option<bool> {
		let is_same = self.last.replace(thread).is_none_or(|last| last == thread);
		self.calm = if is_same {
			self.calm.saturating_add(1).min(CALM)
		} else {
			self.calm.saturating_sub(STEP_OF_A_CROWD)
		};
		let is_wanted = match self.calm {
			0 | 1 => false,
			CALM => true,
			_ => self.is_together,
		};
		(is_wanted != self.is_together).then(|| {
			self.is_together = is_wanted;
			is_wanted
		})
	}
}
