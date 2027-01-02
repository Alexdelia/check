use launcher::{KnownSession, ProcessRow};

use crate::watch::session_set::SessionSet;

const OWN: u32 = 2;

const fn row(number: u32, parent: u32, session: u32, start: u64) -> ProcessRow {
	ProcessRow {
		has_ended: false,
		image: [0; 3],
		number,
		parent,
		session,
		start,
	}
}

fn knowing(number: u32, start: u64) -> SessionSet {
	let session_set = SessionSet::default();
	session_set.keep(KnownSession { number, start });
	session_set
}

#[test]
fn session_of_the_command_is_told_as_long_as_somebody_is_in_it() {
	let session_set = knowing(7, 100);
	let leader = row(7, OWN, 7, 100);
	let member = row(8, 7, 7, 101);
	let orphan = row(8, OWN, 7, 101);
	assert_eq!(session_set.list_among(OWN, &[leader, member]), [7]);
	assert_eq!(session_set.list_among(OWN, &[orphan]), [7]);
	assert_eq!(session_set.list_among(OWN, &[]), Vec::<u32>::new());
	assert!(!session_set.contains(7));
}

#[test]
fn number_that_somebody_else_uses_by_now_is_not_told() {
	for foreign_list in [
		vec![row(7, 1, 7, 200)],
		vec![row(7, 1, 7, 200), row(9, 7, 7, 201)],
		vec![row(9, 1, 7, 201)],
		vec![row(7, OWN, 7, 200)],
	] {
		let told = knowing(7, 100).list_among(OWN, &foreign_list);
		assert_eq!(told, Vec::<u32>::new(), "{foreign_list:?}");
	}
}

#[test]
fn session_that_is_just_being_made_is_kept() {
	let session_set = knowing(7, 100);
	let early = row(7, OWN, 5, 100);
	assert_eq!(session_set.list_among(OWN, &[early]), Vec::<u32>::new());
	assert!(session_set.contains(7));
}
