use crate::place::Follow;

#[test]
fn flag_of_the_call_decides_whether_a_link_is_followed() {
	let (argument, bit) = (3, 0x100);
	let (unless, when) = (
		Follow::Unless { argument, bit },
		Follow::When { argument, bit },
	);
	for (follow, without, with) in [
		(Follow::Always, true, true),
		(Follow::Never, false, false),
		(unless, true, false),
		(when, false, true),
	] {
		assert_eq!(follow.is_wanted(&[0, 0, 0, 0, 0, 0]), without, "{follow:?}");
		assert_eq!(
			follow.is_wanted(&[0, 0, 0, 0x101, 0, 0]),
			with,
			"{follow:?}"
		);
	}
}
