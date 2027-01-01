use object::{archive_table, linked_program, object_table};

use crate::workshop::Workshop;

const BYTE_PER_ROUND: usize = 10;
const CUT_COUNT: usize = 200;
const ROUND_COUNT: usize = 200;
const SEED: u64 = 0x9e37_79b9_7f4a_7c15;
const SMALL_SOURCE: &str =
	"pub static NAME: &str = \"small\"; pub fn number(from: u32) -> u32 { from ^ 3 }";
const SOURCE: &str = r#"use std::collections::BTreeMap;
thread_local! { static SEEN: std::cell::Cell<u32> = const { std::cell::Cell::new(1) } }
pub fn text(number: u32) -> String { format!("{number} {seen}", seen = SEEN.get()) }
pub fn sorted(list: &[u32]) -> BTreeMap<u32, String> { list.iter().map(|n| (*n, text(*n))).collect() }
"#;

fn next(state: &mut u64) -> usize {
	*state ^= *state << 13_u32;
	*state ^= *state >> 7_u32;
	*state ^= *state << 17_u32;
	usize::try_from(*state >> 1).unwrap()
}

fn survives(content: &[u8], read: fn(&[u8])) {
	for part in 0..CUT_COUNT {
		read(&content[..content.len().strict_mul(part).strict_div(CUT_COUNT)]);
	}
	let mut state = SEED;
	for _ in 0..ROUND_COUNT {
		let mut changed = content.to_vec();
		for _ in 0..BYTE_PER_ROUND {
			let at = next(&mut state).strict_rem(changed.len());
			changed[at] = u8::try_from(next(&mut state).strict_rem(256)).unwrap();
		}
		read(&changed);
	}
}

#[test]
fn damaged_object_is_read_without_a_panic() {
	let content = Workshop::new().output(
		"case.rs",
		SOURCE,
		"rustc",
		&["--crate-type=lib", "--emit=obj", "-Copt-level=3"],
	);
	drop(object_table(&content).unwrap());
	survives(&content, |bytes| drop(object_table(bytes)));
}

#[test]
fn damaged_archive_is_read_without_a_panic() {
	let content = Workshop::new().output("case.rs", SMALL_SOURCE, "rustc", &["--crate-type=rlib"]);
	drop(archive_table(&content).unwrap());
	survives(&content, |bytes| drop(archive_table(bytes)));
}

#[test]
fn damaged_program_is_read_without_a_panic() {
	let content =
		Workshop::new().output("case.rs", "fn main() {}", "rustc", &["-Cstrip=debuginfo"]);
	drop(linked_program(&content).unwrap());
	survives(&content, |bytes| drop(linked_program(bytes)));
}
