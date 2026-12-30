use std::time::Duration;

use setting::CacheRule;

pub(crate) const fn age_limit(cache: CacheRule) -> Option<Duration> {
	match cache {
		CacheRule::Content | CacheRule::Never => None,
		CacheRule::For(limit) => Some(limit),
	}
}
