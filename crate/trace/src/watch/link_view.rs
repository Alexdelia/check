use std::fs;
use std::iter;
use std::slice;
use std::sync::Arc;

use crate::action::{Action, ActionKind};
use crate::byte_path::path_buf;
use crate::first_use::FirstUse;
use crate::path_use::Moment;
use crate::run_log::RunLog;
use crate::watch::doubt::Doubt;
use crate::watch::finding::Finding;
use crate::watch::thing::{followed_stamp_at, stamp_at};

const PARENT_STEP: &[u8] = b"/../";

pub(crate) fn action_seen_through(action: &Action, run_log: &mut RunLog) -> Vec<Finding> {
	let follows = match action.kind {
		ActionKind::Bind | ActionKind::Connect => true,
		ActionKind::Note(_, follows) => follows,
		ActionKind::Remove | ActionKind::Rename(_) | ActionKind::Symlink => false,
		ActionKind::OpenAs | ActionKind::Reach | ActionKind::Refuse => {
			return vec![Finding::Done(action.clone())];
		}
	};
	let mut finding_list = Vec::new();
	let mut behind = |path: &[u8]| {
		let way = run_log.link_way(path.to_vec(), follows);
		if way.link_list.is_empty() {
			return path.to_vec();
		}
		finding_list.extend(way.link_list.into_iter().flat_map(link_use));
		for folder in folder_list_before_parent_step(&way.end) {
			run_log.know_folder(&folder);
			finding_list.push(Finding::Folder(folder));
		}
		way.end
	};
	let path = behind(&action.path);
	let target = if matches!(action.kind, ActionKind::Rename(_)) {
		behind(&action.target)
	} else {
		action.target.clone()
	};
	finding_list.push(Finding::Done(Action {
		kind: action.kind,
		path,
		target,
	}));
	finding_list
}

fn add_count(finding_list: &mut Vec<Finding>) {
	let end_list: Vec<Vec<u8>> = finding_list.iter().flat_map(end_list_of).collect();
	for end in end_list {
		let counted = Finding::Counted(end);
		if !finding_list.contains(&counted) {
			finding_list.push(counted);
		}
	}
}

fn end_list_of(finding: &Finding) -> Vec<Vec<u8>> {
	let action_list = if let Finding::Done(action) = finding {
		slice::from_ref(action)
	} else if let Finding::Doubt(doubt) = finding {
		doubt.done.as_slice()
	} else {
		&[]
	};
	action_list
		.iter()
		.flat_map(|action| {
			let target =
				matches!(action.kind, ActionKind::Rename(_)).then(|| action.target.clone());
			iter::once(action.path.clone()).chain(target)
		})
		.collect()
}

fn doubt_seen_through(doubt: &Doubt, run_log: &mut RunLog, finding_list: &mut Vec<Finding>) {
	let mut done = Vec::new();
	for finding in doubt
		.done
		.iter()
		.flat_map(|action| action_seen_through(action, run_log))
	{
		if let Finding::Done(action) = finding {
			done.push(action);
		} else {
			finding_list.push(finding);
		}
	}
	finding_list.push(Finding::Doubt(Doubt {
		done,
		..doubt.clone()
	}));
}

fn folder_list_before_parent_step(path: &[u8]) -> impl Iterator<Item = Vec<u8>> {
	path.windows(PARENT_STEP.len())
		.enumerate()
		.filter(|(_, window)| *window == PARENT_STEP)
		.filter_map(|(at, _)| path.get(..at))
		.filter(|folder| is_real_folder(folder))
		.map(<[u8]>::to_vec)
}

fn is_real_folder(folder: &[u8]) -> bool {
	let name = path_buf(folder.to_vec());
	name.is_dir() && fs::canonicalize(&name).is_ok_and(|real| real == name)
}

fn link_use(link: Vec<u8>) -> [Finding; 2] {
	let own = stamp_at(&link);
	let seen = followed_stamp_at(&link);
	let moment = if own.is_some() && seen.is_none() {
		Moment::Absent
	} else {
		Moment::Stat
	};
	let first = FirstUse {
		own,
		seen: seen.or(own),
	};
	[
		Finding::Named(link.clone(), first),
		Finding::Done(Action::note(link, moment, false)),
	]
}

pub(crate) fn seen_through(finding_list: Arc<[Finding]>, run_log: &mut RunLog) -> Arc<[Finding]> {
	if !run_log.has_own_link() {
		return finding_list;
	}
	let mut found = Vec::new();
	let mut is_through_a_link = false;
	for finding in finding_list.iter() {
		if let Finding::Done(action) = finding {
			let list = action_seen_through(action, run_log);
			is_through_a_link |= list.len() > 1;
			found.extend(list);
		} else if let Finding::Doubt(doubt) = finding {
			let before = found.len();
			doubt_seen_through(doubt, run_log, &mut found);
			is_through_a_link |= found.len() > before.saturating_add(1);
		} else {
			found.push(finding.clone());
		}
	}
	let counts = |finding: &Finding| matches!(finding, Finding::Counted(_));
	if is_through_a_link && found.iter().any(counts) {
		add_count(&mut found);
	}
	found.into()
}
