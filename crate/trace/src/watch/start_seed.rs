use std::fs::{self, File};
use std::os::unix::fs::FileExt as _;

const LENGTH: usize = 16;
const RANDOM: u64 = 25;
const WIDTH_LIST: [usize; 2] = [8, 4];

pub(crate) type StartSeed = [u8; LENGTH];

fn address_in(table: &[u8], width: usize) -> Option<u64> {
	table
		.chunks_exact(width.saturating_mul(2))
		.filter_map(|row| row.split_at_checked(width))
		.find(|(name, _)| number(name) == RANDOM)
		.map(|(_, value)| number(value))
}

fn number(word: &[u8]) -> u64 {
	word.iter()
		.rev()
		.fold(0, |whole, byte| (whole << u8::BITS) | u64::from(*byte))
}

pub(crate) fn start_seed(process: u32) -> Option<StartSeed> {
	let table = fs::read(format!("/proc/{process}/auxv")).ok()?;
	let address = WIDTH_LIST
		.iter()
		.find_map(|width| address_in(&table, *width))?;
	let memory = File::open(format!("/proc/{process}/mem")).ok()?;
	let mut seed = StartSeed::default();
	memory.read_exact_at(&mut seed, address).ok()?;
	Some(seed)
}
