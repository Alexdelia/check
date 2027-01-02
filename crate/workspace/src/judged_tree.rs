use tree::ObjectId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct JudgedTree {
	pub commit: Option<ObjectId>,
	pub id: ObjectId,
}
