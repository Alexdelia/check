use std::future::poll_fn;
use std::task::Poll;

use capture::LocalFuture;

pub(crate) fn give_way() -> LocalFuture<'static, ()> {
	let mut has_waited = false;
	Box::pin(poll_fn(move |context| {
		if has_waited {
			return Poll::Ready(());
		}
		has_waited = true;
		context.waker().wake_by_ref();
		Poll::Pending
	}))
}
