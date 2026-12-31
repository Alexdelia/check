use crate::watch::pace::Pace;

fn change_list(thread_list: impl IntoIterator<Item = u32>) -> Vec<bool> {
	let mut pace = Pace::new();
	thread_list
		.into_iter()
		.filter_map(|thread| pace.next(thread))
		.collect()
}

#[test]
fn single_thread_is_woken_on_the_same_processor() {
	assert_eq!(change_list([1; 40]), [true]);
	let one_after_the_other = (0..40).flat_map(|process| [process; 20]);
	assert_eq!(change_list(one_after_the_other), [true]);
}

#[test]
fn crowd_is_woken_anywhere_until_it_is_gone() {
	let crowd = (0..40).map(|at| at % 8);
	assert_eq!(change_list(crowd.clone()), [true, false]);
	assert_eq!(change_list(crowd.chain([1; 40])), [true, false, true]);
}
