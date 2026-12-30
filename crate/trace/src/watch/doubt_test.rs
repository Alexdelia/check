use std::fs;

use tempfile::TempDir;

use crate::Access;
use crate::action::{Action, ActionKind};
use crate::byte_path::path_buf;
use crate::path_use::Moment;
use crate::run_log::RunLog;
use crate::watch::doubt::{Doubt, DoubtList, Sign};
use crate::watch::thing::Identity;

const LOOKER_LINE: u64 = 2;
const REMOVER: u32 = 1;
const REMOVER_LINE: u64 = 1;

#[test]
fn file_seen_before_its_removal_is_an_input() {
	let folder = TempDir::new().unwrap();
	let file = folder.path().canonicalize().unwrap().join("input");
	fs::write(&file, "good\n").unwrap();
	let path = file.as_os_str().as_encoded_bytes().to_vec();
	let mut doubt_list = DoubtList::default();
	let mut run_log = RunLog::default();
	let doubt = Doubt {
		done: vec![Action::new(ActionKind::Remove, path.clone())],
		otherwise: Vec::new(),
		sign: Sign::Gone {
			before: Identity::at(&path).unwrap(),
			path: path.clone(),
		},
	};
	doubt_list.add(doubt, REMOVER, REMOVER_LINE);
	assert!(!doubt_list.has_happened(REMOVER));
	doubt_list.postpone(LOOKER_LINE);
	run_log.done(Action::note(path.clone(), Moment::Read, true), LOOKER_LINE);
	fs::remove_file(&file).unwrap();
	assert!(doubt_list.has_happened(REMOVER));
	doubt_list.close_all(&mut run_log);
	let trace = run_log.into_trace();
	assert_eq!(trace.access_map.get(&path_buf(path)), Some(&Access::Read));
}
