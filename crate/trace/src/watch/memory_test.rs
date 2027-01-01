use std::sync::mpsc::channel;
use std::thread;

use rustix::thread::gettid;

use crate::watch::allowance::Allowance;
use crate::watch::memory::{MOST_OPEN, Memory};

const TEXT: &[u8] = b"folder/input\0";
const THREAD_COUNT: usize = 12;

#[test]
fn text_of_many_threads_is_read_with_few_files_kept_open() {
	let (sender, receiver) = channel();
	thread::scope(|scope| {
		let mut hold_list = Vec::new();
		for _ in 0..THREAD_COUNT {
			let (hold, end) = channel::<()>();
			let own = sender.clone();
			hold_list.push(hold);
			let _running = scope.spawn(move || {
				own.send(gettid().as_raw_nonzero().get().cast_unsigned())
					.unwrap();
				let _: Option<()> = end.recv().ok();
			});
		}
		let thread_list: Vec<u32> = receiver.iter().take(THREAD_COUNT).collect();
		let address = u64::try_from(TEXT.as_ptr().addr()).unwrap();
		for allowed_count in [0, 2, THREAD_COUNT] {
			let allowance = Allowance::new(allowed_count);
			let mut memory = Memory::new(allowance.clone());
			for thread in thread_list.iter().chain(&thread_list) {
				let found = memory.text(*thread, address).unwrap();
				assert_eq!(found.as_deref(), TEXT.strip_suffix(b"\0"));
			}
			let free_count = allowed_count.saturating_sub(MOST_OPEN);
			assert!(allowance.hold(free_count.saturating_add(1), ()).is_none());
			drop(memory);
			assert!(allowance.hold(allowed_count, ()).is_some());
		}
		drop(hold_list);
	});
	drop(
		Memory::new(Allowance::new(1))
			.read(u32::MAX, 0, 1)
			.unwrap_err(),
	);
}
