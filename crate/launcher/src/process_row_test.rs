use rustix::process::{getpid, getppid, getsid};

use crate::process_row::ProcessRow;

const TEXT: &str = "7 (a ) b) Z 3 7 5 0 -1 4194304 1 2 3 4 5 6 7 8 20 0 1 0 987654 0 0 18446744073709551615 1 1 28 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 47 48";

#[test]
fn row_is_read_behind_a_name_with_a_bracket() {
	assert_eq!(
		ProcessRow::parse(7, TEXT),
		Some(ProcessRow {
			has_ended: true,
			image: [28, 47, 48],
			number: 7,
			parent: 3,
			session: 5,
			start: 987_654,
		})
	);
	assert_eq!(ProcessRow::parse(7, "7 (a) S 3 7"), None);
}

#[test]
fn own_row_is_among_all() {
	let own = getpid().as_raw_nonzero().get().cast_unsigned();
	let row = ProcessRow::of(own).unwrap();
	assert_eq!(
		row.parent.cast_signed(),
		getppid().unwrap().as_raw_nonzero().get()
	);
	assert_eq!(
		row.session.cast_signed(),
		getsid(None).unwrap().as_raw_nonzero().get()
	);
	assert!(!row.has_ended);
	assert!(ProcessRow::all().contains(&row));
}
