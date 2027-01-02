use std::fs;
use std::os::unix::fs::symlink;

use rustix::fs::{AtFlags, CWD, StatxFlags, statx};
use tempfile::TempDir;
use tree::Stamp;

use crate::action::Action;
use crate::path_use::Moment;
use crate::unseen::Unseen;
use crate::watch::finding::Finding;
use crate::watch::known_look::{KnownLookSet, Look, LookWay};

const ABSENT: &[u8] = b"/no such file";

fn is_kept(way: LookWay, finding_list: &[Finding]) -> bool {
	let look = Look {
		folder: None,
		path: ABSENT.to_vec(),
		way,
	};
	let known = KnownLookSet::default();
	known.add(look.clone(), finding_list);
	known.find(&look).is_some()
}

fn note(moment: Moment) -> Finding {
	Finding::Done(Action::note(ABSENT.to_vec(), moment, true))
}

fn seen() -> Finding {
	let found = statx(CWD, "/", AtFlags::empty(), StatxFlags::BASIC_STATS).unwrap();
	Finding::Seen(ABSENT.to_vec(), Stamp::of_statx(&found))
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
		folder: None,
		path: ABSENT.to_vec(),
		way: LookWay::Follows,
	};
	let known = KnownLookSet::default();
	known.add(look.clone(), &[note(Moment::Absent)]);
	known.forget();
	assert!(known.find(&look).is_none());
}

#[test]
fn file_that_came_since_is_looked_at_again() {
	let folder = TempDir::new().unwrap();
	let target = folder.path().join("target");
	let link = folder.path().join("link");
	symlink(&target, &link).unwrap();
	let known = KnownLookSet::default();
	let look_list: Vec<Look> = [&target, &link]
		.into_iter()
		.flat_map(|path| {
			let name = path.file_name().unwrap().as_encoded_bytes().to_vec();
			let whole = path.as_os_str().as_encoded_bytes().to_vec();
			let start = folder.path().as_os_str().as_encoded_bytes().to_vec();
			[(None, whole), (Some(start), name)]
		})
		.map(|(start, path)| Look {
			folder: start,
			path,
			way: LookWay::Opens(0),
		})
		.collect();
	for look in &look_list {
		known.add(look.clone(), &[note(Moment::Absent)]);
		assert!(known.find(look).is_some(), "{look:?}");
	}
	fs::write(&target, "a").unwrap();
	for look in &look_list {
		assert!(known.find(look).is_none(), "{look:?}");
	}
}
