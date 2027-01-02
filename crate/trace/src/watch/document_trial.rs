use crate::watch::part_arena::PartId;

#[derive(Clone, Copy, Debug)]
pub(crate) struct DocumentTrial {
	pub before: PartId,
	pub next: PartId,
	pub process: u32,
}
