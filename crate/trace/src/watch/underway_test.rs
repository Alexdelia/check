use std::slice;

use crate::action::{Action, ActionKind};
use crate::path_use::Moment;
use crate::watch::doubt::{Doubt, Sign};
use crate::watch::effect::Effect;
use crate::watch::finding::Finding;
use crate::watch::process_state::Underway;
use crate::watch::underway::{Order, UnderwayMap};

const ENDED: Underway = Underway {
	number: 0,
	thread: u32::MAX,
};

fn linked() -> Finding {
	Finding::Doubt(Doubt {
		done: vec![Action::new(ActionKind::Symlink, b"/a".to_vec())],
		otherwise: Vec::new(),
		sign: Sign::Linked(b"/a".to_vec()),
	})
}

#[test]
fn thread_that_has_ended_holds_nobody() {
	let look = Finding::Done(Action::note(b"/a".to_vec(), Moment::Absent, true));
	for (finding, expected) in [
		(look, Order::Untouched),
		(linked(), Order::Kept(vec![ENDED.thread])),
	] {
		let mut underway_map = UnderwayMap::default();
		underway_map.add(ENDED, slice::from_ref(&finding));
		assert_eq!(
			underway_map.await_before(Effect::Looks, |_| false),
			expected
		);
		underway_map.add(ENDED, &[finding]);
		assert_eq!(
			underway_map.await_before(Effect::Moves, |_| false),
			Order::Kept(vec![ENDED.thread])
		);
		assert_eq!(
			underway_map.await_before(Effect::Moves, |_| false),
			Order::Untouched
		);
	}
}
