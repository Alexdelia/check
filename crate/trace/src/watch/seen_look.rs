use std::sync::Arc;

use crate::watch::finding::Finding;

#[derive(Clone, Debug)]
pub(crate) struct SeenLook {
	pub answer: LookAnswer,
	pub finding_list: Option<Arc<[Finding]>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LookAnswer {
	Absent,
	There,
}
