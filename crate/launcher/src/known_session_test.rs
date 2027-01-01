use crate::known_session::KnownSession;
use crate::process_row::ProcessRow;

const KNOWN: KnownSession = KnownSession {
	number: 7,
	start: 100,
};

const fn row(number: u32, session: u32, start: u64) -> ProcessRow {
	ProcessRow {
		has_ended: false,
		image: [0; 3],
		number,
		parent: 1,
		session,
		start,
	}
}

fn member_list(row_list: &[ProcessRow]) -> Vec<u32> {
	KNOWN
		.member_list(row_list)
		.iter()
		.map(|row| row.number)
		.collect()
}

#[test]
fn member_stays_known_when_the_leader_has_ended() {
	let row_list = [row(7, 7, 100), row(8, 7, 101), row(9, 5, 101)];
	assert_eq!(member_list(&row_list), [7, 8]);
	assert_eq!(member_list(&row_list[1..]), [8]);
	assert!(!KNOWN.is_over(&row_list[1..]));
	assert!(KNOWN.is_over(&row_list[2..]));
}

#[test]
fn number_that_somebody_else_took_over_is_another_session() {
	let row_list = [row(7, 7, 200), row(8, 7, 201)];
	assert_eq!(member_list(&row_list), Vec::<u32>::new());
	assert!(KNOWN.is_over(&row_list));
}

#[test]
fn leader_that_is_about_to_make_its_session_is_waited_for() {
	assert!(!KNOWN.is_over(&[row(7, 5, 100)]));
}
