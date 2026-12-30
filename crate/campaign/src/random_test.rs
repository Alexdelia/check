use crate::random::Random;

#[test]
fn the_same_step_draws_the_same_numbers() {
	let draw = |seed, step| {
		let mut random = Random::of_step(seed, step);
		[random.next(), random.next(), random.next()]
	};
	assert_eq!(draw(7, 3), draw(7, 3));
	assert_ne!(draw(7, 3), draw(7, 4));
	assert_ne!(draw(7, 3), draw(8, 3));
}

#[test]
fn a_weight_of_0_is_never_drawn_and_every_other_is() {
	let mut random = Random::of_step(1, 1);
	let item_list = [(0, "never"), (3, "often"), (0, "never"), (1, "seldom")];
	let drawn: Vec<&str> = (0..200_u8)
		.filter_map(|_| random.weighted(&item_list).copied())
		.collect();
	assert_eq!(drawn.len(), 200);
	assert!(!drawn.contains(&"never"));
	assert!(drawn.contains(&"often"));
	assert!(drawn.contains(&"seldom"));
}

#[test]
fn nothing_to_draw_from_is_no_panic() {
	let mut random = Random::of_step(1, 1);
	assert_eq!(random.choice::<u8>(&[]), None);
	assert_eq!(random.weighted::<u8>(&[(0, 1)]), None);
}
