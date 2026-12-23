use std::panic::resume_unwind;
use std::thread;

pub(crate) fn both<Left, Right, LeftWork, RightWork>(
	left: LeftWork,
	right: RightWork,
) -> (Left, Right)
where
	Left: Send,
	LeftWork: FnOnce() -> Left + Send,
	RightWork: FnOnce() -> Right,
{
	thread::scope(|scope| {
		let worker = scope.spawn(left);
		let right_output = right();
		let left_output = worker
			.join()
			.unwrap_or_else(|payload| resume_unwind(payload));
		(left_output, right_output)
	})
}
