use std::pin::pin;
use std::task::{Context, Poll, Waker};

pub(crate) fn wait<F>(future: F) -> F::Output
where
	F: Future,
{
	let mut pinned = pin!(future);
	let mut context = Context::from_waker(Waker::noop());
	loop {
		if let Poll::Ready(output) = pinned.as_mut().poll(&mut context) {
			return output;
		}
	}
}
