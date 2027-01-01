use proc::Leftover;

use crate::leftover_text::leftover_text;

fn leftover(name: &str, pid: u32) -> Leftover {
	Leftover {
		name: name.into(),
		pid,
	}
}

#[test]
fn each_process_left_is_named_until_there_are_too_many() {
	assert_eq!(leftover_text(&[]), None);
	assert_eq!(
		leftover_text(&[leftover("postgres", 4711)]).as_deref(),
		Some("left running: postgres (pid 4711), ended")
	);
	assert_eq!(
		leftover_text(&[leftover("postgres", 4711), leftover("postgres", 4711)]).as_deref(),
		Some("left running: postgres (pid 4711), ended")
	);
	let many: Vec<Leftover> = (1..=6).map(|pid| leftover("sleep", pid)).collect();
	assert_eq!(
		leftover_text(&many).as_deref(),
		Some(
			"left running: sleep (pid 1), sleep (pid 2), sleep (pid 3), sleep (pid 4), +2 more, ended"
		)
	);
}
