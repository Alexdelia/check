use std::time::SystemTime;

use clock::{Clock as _, SystemClock};

use crate::stored_env::StoredEnv;
use crate::{ShellEnv, ShellRequest};

#[must_use]
pub fn cached_env(request: &ShellRequest<'_>) -> Option<ShellEnv> {
	let now = SystemTime::try_from(SystemClock::start().now()).ok()?;
	cached_env_at(request, now)
}

pub(crate) fn cached_env_at(request: &ShellRequest<'_>, now: SystemTime) -> Option<ShellEnv> {
	StoredEnv::read(request, now).map(|stored| stored.env(request))
}
