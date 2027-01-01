use std::iter;
use std::time::Duration;

use proptest::collection::vec;
use proptest::prop_oneof;
use proptest::sample::select;
use proptest::strategy::Strategy;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

use crate::test_support::{
	DiskStep, FOLDER_LIST, KnownWorktree, NAME_LIST, RULE_LIST, RandomPlace, RandomStep, Repository,
};

const CAMPAIGN_CASE_COUNT: u32 = 100;
const CAMPAIGN_STEP_COUNT: usize = 50;
const MOMENT_LIST: [Duration; 3] = [Duration::ZERO, Duration::from_millis(120), SETTLED];
const SETTLED: Duration = Duration::from_secs(10);
const STEP_COUNT: usize = 8;

#[derive(Clone, Debug)]
struct Turn {
	moment: Duration,
	step_list: Vec<(RandomStep, RandomPlace)>,
}

fn place() -> impl Strategy<Value = RandomPlace> {
	(
		0..FOLDER_LIST.len(),
		0..NAME_LIST.len(),
		0..FOLDER_LIST.len(),
		0..NAME_LIST.len(),
		0..RULE_LIST.len(),
	)
		.prop_map(
			|(folder, name, other_folder, other_name, rule)| RandomPlace {
				folder,
				name,
				other_folder,
				other_name,
				rule,
			},
		)
}

fn step() -> impl Strategy<Value = RandomStep> {
	let step_list: Vec<RandomStep> = RandomStep::WEIGHTED_LIST
		.into_iter()
		.flat_map(|(weight, step)| iter::repeat_n(step, weight))
		.collect();
	select(step_list)
}

fn turn() -> impl Strategy<Value = Turn> {
	(select(MOMENT_LIST.to_vec()), vec((step(), place()), 1..4))
		.prop_map(|(moment, step_list)| Turn { moment, step_list })
}

fn rule_edited_in_a_moved_folder() -> impl Strategy<Value = Vec<Turn>> {
	(place(), 0..RULE_LIST.len(), select(MOMENT_LIST.to_vec())).prop_map(|(place, rule, moment)| {
		let edited = RandomPlace { rule, ..place };
		vec![
			Turn {
				moment: SETTLED,
				step_list: vec![(RandomStep::Disk(DiskStep::MoveIn), place)],
			},
			Turn {
				moment,
				step_list: vec![(RandomStep::Disk(DiskStep::EditMovedRule), edited)],
			},
		]
	})
}

fn episode() -> impl Strategy<Value = Vec<Turn>> {
	prop_oneof![
		7 => turn().prop_map(|turn| vec![turn]),
		1 => rule_edited_in_a_moved_folder(),
	]
}

fn walk(seed: u8, case_count: u32, step_count: usize) {
	let config = Config {
		cases: case_count,
		failure_persistence: None,
		max_shrink_iters: 400,
		..Config::default()
	};
	let random = TestRng::from_seed(RngAlgorithm::ChaCha, &[seed; 32]);
	TestRunner::new_with_rng(config, random)
		.run(&vec(episode(), step_count), |episode_list| {
			let known = KnownWorktree::of(Repository::with_user_config());
			for (position, turn) in episode_list.iter().flatten().enumerate() {
				for (step, place) in &turn.step_list {
					step.run(&known.repository, *place);
				}
				known.agree_after(turn.moment, &format!("turn {position}"));
			}
			Ok(())
		})
		.unwrap();
}

#[test]
fn own_listing_is_the_one_of_git_after_each_random_step_1() {
	walk(1, 1, STEP_COUNT);
}

#[test]
fn own_listing_is_the_one_of_git_after_each_random_step_2() {
	walk(2, 1, STEP_COUNT);
}

#[test]
fn own_listing_is_the_one_of_git_after_each_random_step_3() {
	walk(3, 1, STEP_COUNT);
}

#[test]
#[ignore = "15000 comparisons, minutes: run it after a change of the listing"]
fn campaign() {
	for seed in 11..14 {
		walk(seed, CAMPAIGN_CASE_COUNT, CAMPAIGN_STEP_COUNT);
	}
}
