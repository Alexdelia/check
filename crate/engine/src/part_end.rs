use proc::{End, RunStop};
use trace::{Part, Report};
use ui::ChildExit;

const CUT_SHORT: &str = "the command did not come to its own end";

pub(crate) type RunEnd = (Option<RunStop>, End);

pub(crate) fn part_list_after(report: &mut Report, end: Option<RunEnd>) -> Vec<Part> {
	let mut part_list = report.part_list.split_off(0);
	match end {
		None | Some((Some(RunStop::OutputLimit), _) | (None, End::SpawnFailed(_))) => {
			for part in &mut part_list {
				part.cut_short(CUT_SHORT);
			}
		}
		Some((None, End::Exited(None | Some(ChildExit::Signal(_))))) => {
			for part in &mut part_list {
				let name = (part.process, part.number);
				part.is_open |= report.at_work_list.contains(&name);
			}
		}
		Some(
			(None, End::Exited(Some(ChildExit::Code(_))))
			| (Some(RunStop::Stopped | RunStop::TimedOut), _),
		) => {}
	}
	part_list
}
