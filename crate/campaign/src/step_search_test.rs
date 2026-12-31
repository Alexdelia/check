use crate::step_search::StepSearch;

fn searched(needed: &[u32], last: u32, left: usize) -> (Option<Vec<u32>>, usize, bool) {
	let all: Vec<u32> = (1..=last).collect();
	let mut search = StepSearch {
		is_cut: false,
		is_shown: |part: &[u32]| Ok(needed.iter().all(|step| part.contains(step))),
		left,
	};
	let found = search.shortest(&all).expect("no answer");
	(found, left.saturating_sub(search.left), search.is_cut)
}

#[test]
fn the_smallest_set_is_found_in_few_tries() {
	let (found, tries, is_cut) = searched(&[3, 95, 168], 168, 200);
	assert_eq!(found, Some(vec![3, 95, 168]));
	assert!(!is_cut);
	assert!(tries < 40, "{tries}");
	assert_eq!(searched(&[168], 168, 24), (Some(vec![168]), 1, false));
	assert_eq!(searched(&[1], 1, 1), (Some(vec![1]), 1, false));
}

#[test]
fn a_search_that_ran_out_of_tries_says_so() {
	let (found, tries, is_cut) = searched(&[3, 95, 168], 168, 12);
	assert!(found.expect("not seen").len() > 3);
	assert_eq!((tries, is_cut), (12, true));
	assert_eq!(searched(&[1, 168], 168, 3), (None, 3, true));
}

#[test]
fn what_is_never_seen_again_is_no_set() {
	assert_eq!(searched(&[200], 168, 24), (None, 6, false));
}
