use std::time::Duration;

use capture::LocalFuture;
use clock::Clock;

const NOTICE_AFTER: Duration = Duration::from_secs(10);

pub(crate) fn told_when_long<'call, T>(
	clock: &'call dyn Clock,
	tell: &'call dyn Fn() -> bool,
	mut wait: LocalFuture<'call, T>,
) -> LocalFuture<'call, T>
where
	T: 'call,
{
	Box::pin(async move {
		loop {
			tokio::select! {
				biased;
				end = &mut wait => return end,
				() = clock.sleep(NOTICE_AFTER) => {}
			}
			if tell() {
				return wait.await;
			}
		}
	})
}
