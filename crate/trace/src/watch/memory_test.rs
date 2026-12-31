use std::sync::mpsc::channel;
use std::thread;

use rustix::thread::gettid;

use crate::watch::memory::Memory;

const TEXT: &[u8] = b"folder/input\0";
const THREAD_COUNT: usize = 12;

#[test]
fn text_of_many_threads_is_read_again_and_again() {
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
		let mut memory = Memory::default();
		for thread in thread_list.iter().chain(&thread_list) {
			let found = memory.text(*thread, address).unwrap();
			assert_eq!(found.as_deref(), TEXT.strip_suffix(b"\0"));
		}
		drop(hold_list);
	});
	drop(Memory::default().read(u32::MAX, 0, 1).unwrap_err());
}
