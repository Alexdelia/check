use crate::living_process::LivingProcess;

#[test]
fn process_lives_from_its_birth_or_its_first_call_to_its_end() {
	let mut living = LivingProcess::default();
	assert_eq!(living.first(), None);
	living.heard(1);
	living.born(2);
	living.heard(2);
	living.ended(1);
	assert_eq!(living.first(), Some(2));
	living.ended(2);
	assert_eq!(living.first(), None);
}

#[test]
fn birth_told_after_the_end_is_no_new_life() {
	let mut living = LivingProcess::default();
	living.ended(2);
	living.born(2);
	assert_eq!(living.first(), None);
	living.heard(3);
	living.ended(3);
	living.born(3);
	assert_eq!(living.first(), None);
}

#[test]
fn number_used_again_is_a_new_life() {
	let mut living = LivingProcess::default();
	living.born(2);
	living.ended(2);
	living.born(2);
	assert_eq!(living.first(), Some(2));
}
