use std::sync::Arc;

use crate::action::{Action, ActionKind};
use crate::first_use::FirstUse;
use crate::path_use::Moment;
use crate::run_log::RunLog;
use crate::watch::doubt::Doubt;
use crate::watch::finding::Finding;
use crate::watch::thing::{followed_stamp_at, stamp_at};

pub(crate) fn action_seen_through(action: &Action, run_log: &RunLog) -> Vec<Finding> {
	let follows = match action.kind {
		ActionKind::Bind => true,
		ActionKind::Note(_, follows) => follows,
		ActionKind::Connect
		| ActionKind::OpenAs
		| ActionKind::Reach
		| ActionKind::Refuse
		| ActionKind::Remove
		| ActionKind::Rename(_)
		| ActionKind::Symlink => return vec![Finding::Done(action.clone())],
	};
	let way = run_log.link_way(action.path.clone(), follows);
	if way.link_list.is_empty() {
		return vec![Finding::Done(action.clone())];
	}
	way.link_list
		.into_iter()
		.flat_map(link_use)
		.chain([Finding::Done(Action {
			path: way.end,
			..action.clone()
		})])
		.collect()
}

fn add_count(finding_list: &mut Vec<Finding>) {
	let is_counted = |list: &[Finding], path: &[u8]| {
		list.iter()
			.any(|one| matches!(one, Finding::Counted(known) if known == path))
	};
	let end_list: Vec<Vec<u8>> = finding_list
		.iter()
		.filter_map(|finding| {
			let Finding::Done(action) = finding else {
				return None;
			};
			Some(action.path.clone())
		})
		.collect();
	for end in end_list {
		if !is_counted(finding_list, &end) {
			finding_list.push(Finding::Counted(end));
		}
	}
}

fn doubt_seen_through(doubt: &Doubt, run_log: &RunLog, finding_list: &mut Vec<Finding>) {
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

pub(crate) fn seen_through(finding_list: Arc<[Finding]>, run_log: &RunLog) -> Arc<[Finding]> {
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
			doubt_seen_through(doubt, run_log, &mut found);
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
