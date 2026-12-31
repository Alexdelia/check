use std::path::Path;

use tempfile::NamedTempFile;

use tree::Stamp;

use crate::action::{Action, ActionKind};
use crate::path_log::Landing;
use crate::path_use::Moment;
use crate::watch::doubt::{Doubt, Sign};
use crate::watch::effect::{Effect, effect_of};
use crate::watch::finding::Finding;
use crate::watch::thing::stamp_at;

fn doubt(kind: ActionKind, sign: Sign) -> Finding {
	Finding::Doubt(Doubt {
		done: vec![Action::new(kind, b"/a".to_vec())],
		otherwise: Vec::new(),
		sign,
	})
}

fn note(moment: Moment) -> Finding {
	Finding::Done(Action::note(b"/a".to_vec(), moment, true))
}

fn there(path: &Path) -> Stamp {
	stamp_at(path.as_os_str().as_encoded_bytes()).unwrap()
}

#[test]
fn change_that_shows_other_content_moves() {
	let file = NamedTempFile::new().unwrap();
	let gone = Sign::Gone {
		before: there(file.path()),
		path: b"/a".to_vec(),
	};
	let made = ActionKind::Note {
		follows: true,
		moment: Moment::Write,
	};
	for (finding, expected) in [
		(note(Moment::Read), Effect::Looks),
		(note(Moment::Mode), Effect::Permits),
		(doubt(made, Sign::Made(b"/a".to_vec())), Effect::Looks),
		(doubt(made, Sign::Linked(b"/a".to_vec())), Effect::Moves),
		(doubt(ActionKind::Remove, gone.clone()), Effect::Looks),
		(
			doubt(ActionKind::Rename(Landing::Fresh), gone),
			Effect::Moves,
		),
	] {
		let text = format!("{finding:?}");
		assert_eq!(
			effect_of(&[note(Moment::Stat), finding]),
			expected,
			"{text}"
		);
	}
	assert_eq!(effect_of(&[]), Effect::Looks);
}

#[test]
fn look_waits_for_changes_and_a_move_for_everything() {
	for (own, other, expected) in [
		(Effect::Looks, Effect::Looks, false),
		(Effect::Looks, Effect::Permits, true),
		(Effect::Looks, Effect::Moves, true),
		(Effect::Moves, Effect::Looks, true),
	] {
		assert_eq!(own.waits_for(other), expected, "{own:?} {other:?}");
	}
}
