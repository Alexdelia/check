use std::sync::Arc;

use crate::watch::image_trail::Image;
use crate::watch::start_seed::StartSeed;
use crate::watch::start_trial::{StartOutcome, StartTrial};

const BEFORE: Image = image([1, 2, 3]);
const NEW_SEED: StartSeed = [2; 16];
const SEED: StartSeed = [1; 16];
const STARTER: u32 = 7;

const fn image(layout: [u64; 3]) -> Image {
	Image { layout, session: 1 }
}

fn outcome(
	before: Option<Image>,
	now: Image,
	caller: Option<u32>,
	seed: Option<StartSeed>,
) -> StartOutcome {
	let trial = StartTrial {
		before: Arc::default(),
		next: None,
		program: Arc::default(),
		seed: Some(SEED),
		thread: STARTER,
	};
	trial.outcome(before, now, caller, || seed)
}

#[test]
fn memory_tells_whether_a_program_began() {
	let moved = image([1, 2, 4]);
	for (before, now, caller, seed, expected) in [
		(None, BEFORE, Some(STARTER), None, StartOutcome::Started),
		(Some(BEFORE), moved, None, None, StartOutcome::Started),
		(
			Some(BEFORE),
			BEFORE,
			None,
			Some(NEW_SEED),
			StartOutcome::Started,
		),
		(
			Some(BEFORE),
			BEFORE,
			Some(STARTER),
			Some(SEED),
			StartOutcome::Failed,
		),
		(
			Some(BEFORE),
			BEFORE,
			Some(STARTER),
			None,
			StartOutcome::Unsure,
		),
		(
			Some(BEFORE),
			BEFORE,
			Some(8),
			Some(SEED),
			StartOutcome::Open,
		),
		(Some(BEFORE), BEFORE, None, None, StartOutcome::Open),
	] {
		assert_eq!(
			outcome(before, now, caller, seed),
			expected,
			"{before:?} {now:?} {caller:?} {seed:?}"
		);
	}
}
