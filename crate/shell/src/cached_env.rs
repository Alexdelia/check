use crate::stored_env::StoredEnv;
use crate::{ShellEnv, ShellRequest};

#[must_use]
pub fn cached_env(request: &ShellRequest<'_>) -> Option<ShellEnv> {
	StoredEnv::read(request).map(|stored| stored.env(request))
}
