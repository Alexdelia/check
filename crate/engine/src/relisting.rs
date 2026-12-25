use std::cell::Cell;
use std::fmt::{self, Debug, Formatter};
use std::io;
use std::rc::Rc;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use tokio::sync::Mutex;

type Listed<Listing> = Option<(u64, Arc<Listing>)>;

pub(crate) struct Relisting<Listing> {
	kept: Mutex<Listed<Listing>>,
	turn: Rc<Turn>,
}

#[derive(Debug, Default)]
pub(crate) struct Turn {
	count: Cell<u64>,
}

impl<Listing> Debug for Relisting<Listing> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Relisting")
			.field("turn", &self.turn)
			.finish_non_exhaustive()
	}
}

impl<Listing> Relisting<Listing>
where
	Listing: Send + Sync + 'static,
{
	pub(crate) fn after<Work>(
		&self,
		ended: u64,
		work: Work,
	) -> LocalFuture<'_, io::Result<Arc<Listing>>>
	where
		Work: FnOnce() -> io::Result<Listing> + Send + 'static,
	{
		Box::pin(async move {
			let mut kept = self.kept.lock().await;
			if let Some((begun, listing)) = kept.as_ref()
				&& *begun > ended
			{
				return Ok(Arc::clone(listing));
			}
			let begun = self.turn.next();
			let listing = Arc::new(on_thread(work).await??);
			*kept = Some((begun, Arc::clone(&listing)));
			drop(kept);
			Ok(listing)
		})
	}

	pub(crate) fn new(turn: &Rc<Turn>) -> Self {
		Self {
			kept: Mutex::const_new(None),
			turn: Rc::clone(turn),
		}
	}
}

impl Turn {
	pub(crate) fn next(&self) -> u64 {
		let turn = self.count.get().saturating_add(1);
		self.count.set(turn);
		turn
	}
}
