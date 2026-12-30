pub(crate) const RUNNING_VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) fn not_known(kind: &str, name: &str) -> String {
	format!("unknown {kind} '{name}', check {RUNNING_VERSION} does not know it")
}
