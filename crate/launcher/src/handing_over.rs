use rustix::net::SendFlags;

pub(crate) const HANDING_OVER: SendFlags = SendFlags::CONFIRM
	.union(SendFlags::DONTROUTE)
	.union(SendFlags::MORE)
	.union(SendFlags::NOSIGNAL);
