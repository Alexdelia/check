use rustix::fs::{AtFlags, CWD, StatxFlags, statx};
use tree::Stamp;

use crate::action::Action;
use crate::path_use::Moment;
use crate::unseen::Unseen;
use crate::watch::finding::Finding;
use crate::watch::known_look::{KnownLookSet, Look, LookWay};

fn is_kept(way: LookWay, finding_list: &[Finding]) -> bool {
	let look = Look {
		path: b"/a".to_vec(),
		way,
	};
	let known = KnownLookSet::default();
	known.add(look.clone(), finding_list);
	known.contains(&look)
}

fn note(moment: Moment) -> Finding {
	Finding::Done(Action::note(b"/a".to_vec(), moment, true))
}

fn seen() -> Finding {
	let found = statx(CWD, "/", AtFlags::empty(), StatxFlags::BASIC_STATS).unwrap();
	Finding::Seen(b"/a".to_vec(), Stamp::of_statx(&found))
}

#[test]
fn look_is_known_only_when_everybody_would_see_the_same() {
	let opens = LookWay::Opens(0);
	for (way, finding_list, expected) in [
		(LookWay::Follows, vec![seen(), note(Moment::Stat)], true),
		(LookWay::OfLink, vec![note(Moment::Absent)], true),
		(LookWay::Follows, vec![note(Moment::Stat)], false),
		(opens, vec![seen(), note(Moment::Read)], true),
		(opens, vec![seen(), note(Moment::Stat)], false),
		(opens, vec![note(Moment::Absent)], true),
		(LookWay::Follows, Vec::new(), false),
	] {
		assert_eq!(is_kept(way, &finding_list), expected, "{finding_list:?}");
	}
	let unseen = Finding::Unseen(Unseen::NotFollowed("a".to_owned()));
	assert!(!is_kept(LookWay::Follows, &[seen(), unseen]));
}

#[test]
fn nothing_is_known_after_a_change() {
	let look = Look {
		path: b"/a".to_vec(),
		way: LookWay::Follows,
	};
	let known = KnownLookSet::default();
	known.add(look.clone(), &[note(Moment::Absent)]);
	known.forget();
	assert!(!known.contains(&look));
}
