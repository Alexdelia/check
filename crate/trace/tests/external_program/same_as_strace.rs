use std::fs;
use std::sync::OnceLock;

use capture::{Call, Capture as _, System};
use proptest::collection::vec as list;
use proptest::prelude::{ProptestConfig, Strategy, prop_assert_eq, proptest};
use proptest::test_runner::RngSeed;
use tempfile::TempDir;

use crate::judge::{assert_nothing_missed, missed};

const CASE_COUNT: u32 = 6;
const DEED_COUNT: usize = 31;
const HARD_LINK: usize = 24;
const KNOW_THE_FOLDER: &str = "cd \"$PWD/d\"; cd \"$OLDPWD\"";
const MIX_SETUP: &str =
	"mkdir -p d/e; echo a >a; echo b >d/b; ln -s d l; ln -s a k; ln -s gone g; echo e >d/e/e";
const NAME_LIST: [&str; 15] = [
	"a", "b", "d", "d/", "d/../a", "d/b", "d/e", "d/n", "g", "gone/x", "k", "l", "l/b", "l/n", "n",
];
const SOURCE: &str = include_str!("../fixture/file_mix.c");

static FILE_MIX: OnceLock<(TempDir, String)> = OnceLock::new();

fn deed_list() -> impl Strategy<Value = Vec<(usize, usize, usize)>> {
	list(
		(
			(0..DEED_COUNT).prop_filter("2 names of 1 file", |deed| *deed != HARD_LINK),
			0..NAME_LIST.len(),
			0..NAME_LIST.len(),
		),
		1..30,
	)
}

fn whole(name: &str) -> String {
	let inside = name.trim_end_matches('/').trim_start_matches("d/../");
	inside
		.strip_prefix('l')
		.map_or_else(|| inside.to_owned(), |rest| format!("d{rest}"))
}

fn mix(program: &str, deed_list: &[(usize, usize, usize)]) -> String {
	deed_list
		.iter()
		.filter(|(_, one, two)| whole(NAME_LIST[*one]) != whole(NAME_LIST[*two]))
		.fold(
			format!("{KNOW_THE_FOLDER}; exec {program}"),
			|line, (deed, one, two)| {
				let (first, second) = (NAME_LIST[*one], NAME_LIST[*two]);
				format!("{line} {deed} {first} {second}")
			},
		)
}

#[test]
fn shell_script_with_pipes_and_redirects() {
	assert_nothing_missed(
		"mkdir d; printf 'b\\na\\n' >d/list; echo x >log",
		"sort <d/list | tee copy | (cd d; cat - ./list ../missing 2>/dev/null) >both; cat both >>log; (exit 0); for one in d/*; do test -s $one; done; rm copy; mv both d/kept; ln -s d/kept now; cat now",
	);
}

#[test]
fn git() {
	assert_nothing_missed(
		"git init --quiet; git config gc.auto 0; git config maintenance.auto false; mkdir d; echo a >d/a; echo b >b; touch -d 2020-01-01 d/a b; git add .; GIT_AUTHOR_DATE=@1577836800 GIT_COMMITTER_DATE=@1577836800 git -c user.name=a -c user.email=a@b.c commit --quiet -m one; echo c >>b; touch -d 2020-01-02 b",
		"git status --short; git diff --stat; git log --oneline >log; git add b",
	);
}

#[test]
fn chain_of_programs() {
	assert_nothing_missed(
		"mkdir bin; printf '#!%s\\nexec env inner \"$@\"\\n' \"$BASH\" >bin/outer; printf '#!%s\\nexec cat \"$1\"\\n' \"$BASH\" >bin/inner; chmod +x bin/*; echo a >a",
		"PATH=$PWD/bin:$PATH; nice timeout 9 outer a",
	);
}

#[test]
fn cargo_with_a_small_crate() {
	assert_nothing_missed(
		"mkdir -p src home/cargo target; printf '[package]\\nname = \"a\"\\nversion = \"0.0.0\"\\nedition = \"2024\"\\n' >Cargo.toml; echo 'mod b; fn main() { b::b(); }' >src/main.rs; echo 'pub(crate) fn b() {}' >src/b.rs",
		"CARGO_INCREMENTAL=0 CARGO_HOME=$PWD/home/cargo cargo check --quiet --offline",
	);
}

fn file_mix() -> &'static str {
	&FILE_MIX
		.get_or_init(|| {
			let folder = TempDir::new().unwrap();
			let name = folder.path().join("mix").display().to_string();
			let source = format!("{name}.c");
			fs::write(&source, SOURCE).unwrap();
			let call = Call::new("cc", folder.path()).argument_list(["-o", &name, &source]);
			assert!(System.run(&call).unwrap().passed());
			(folder, name)
		})
		.1
}

proptest! {
	#![proptest_config(ProptestConfig {
		cases: CASE_COUNT,
		failure_persistence: None,
		max_shrink_iters: 60,
		rng_seed: RngSeed::Fixed(7),
		..ProptestConfig::default()
	})]

	#[test]
	fn random_mix_of_file_calls(deed_list in deed_list()) {
		let program = file_mix();
		prop_assert_eq!(missed(MIX_SETUP, &mix(program, &deed_list)), None);
	}
}
