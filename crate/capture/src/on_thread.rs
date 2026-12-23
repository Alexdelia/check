use std::io;
use std::thread;

use futures::channel::oneshot;

pub async fn on_thread<T, Work>(work: Work) -> io::Result<T>
where
	T: Send + 'static,
	Work: FnOnce() -> T + Send + 'static,
{
	let (sender, receiver) = oneshot::channel();
	drop(thread::Builder::new().spawn(move || drop(sender.send(work())))?);
	receiver.await.map_err(io::Error::other)
}
