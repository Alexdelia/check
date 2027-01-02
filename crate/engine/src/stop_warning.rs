use std::pin::pin;

pub(crate) async fn warned_before_a_stop<Ended>(
	stop: impl Future<Output = ()>,
	warn: impl FnOnce(),
	running: impl Future<Output = Ended>,
) -> Ended {
	let mut run = pin!(running);
	tokio::select! {
		biased;
		() = stop => warn(),
		ended = &mut run => return ended,
	}
	run.await
}
