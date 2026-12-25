use serde::Serialize;

use crate::HookError;

const FIELD_COUNT: usize = 4;
const OBJECT_ID_LENGTH_LIST: [usize; 2] = [40, 64];

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PushUpdate {
	pub local_id: String,
	pub local_ref: String,
	pub remote_id: String,
	pub remote_ref: String,
}

impl PushUpdate {
	#[must_use]
	pub fn is_deletion(&self) -> bool {
		is_zero(&self.local_id)
	}

	#[must_use]
	pub fn is_new(&self) -> bool {
		is_zero(&self.remote_id)
	}

	fn parse(line: &str) -> Option<Self> {
		let mut field_list = line.rsplitn(FIELD_COUNT, ' ');
		let remote_id = field_list.next().filter(|id| is_object_id(id))?;
		let remote_ref = field_list.next().filter(|name| !name.is_empty())?;
		let local_id = field_list.next().filter(|id| is_object_id(id))?;
		let local_ref = field_list.next().filter(|name| !name.is_empty())?;
		Some(Self {
			local_id: local_id.to_owned(),
			local_ref: local_ref.to_owned(),
			remote_id: remote_id.to_owned(),
			remote_ref: remote_ref.to_owned(),
		})
	}
}

pub fn push_update_list(stdin: &[u8]) -> Result<Vec<PushUpdate>, HookError> {
	if stdin.is_empty() {
		return Ok(Vec::new());
	}
	stdin
		.strip_suffix(b"\n")
		.unwrap_or(stdin)
		.split(|byte| *byte == b'\n')
		.map(|byte_list| {
			let line = String::from_utf8_lossy(byte_list);
			PushUpdate::parse(&line).ok_or_else(|| {
				HookError::new(&format!(
					"pre-push stdin: not a '<local ref> <local id> <remote ref> <remote id>' line: '{quoted}'",
					quoted = line.escape_debug()
				))
			})
		})
		.collect()
}

fn is_object_id(text: &str) -> bool {
	is_zero(text)
		|| OBJECT_ID_LENGTH_LIST.contains(&text.len())
			&& text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_zero(text: &str) -> bool {
	!text.is_empty() && text.bytes().all(|byte| byte == b'0')
}
