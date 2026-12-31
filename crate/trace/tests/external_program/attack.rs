use std::path::Path;

use trace::RecordedInput;

use crate::project::Project;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Attack {
	pub change: &'static str,
	pub script: &'static str,
	pub setup: &'static str,
	pub touched: &'static str,
}

impl Attack {
	fn assert_seen_in(&self, project: &Project) {
		let recorded = self.recorded_in(project);
		assert!(project.passes(self.change), "{self:?}");
		assert!(
			!project.passes(self.script),
			"the change does not matter: {self:?}"
		);
		assert_ne!(project.difference(&recorded), None, "false pass: {self:?}");
		assert!(
			self.touched.starts_with("..") || recorded.touches(Path::new(self.touched)),
			"not touched: {self:?}"
		);
	}

	fn assert_unmoved_in(&self, project: &Project) {
		let recorded = self.recorded_in(project);
		assert!(project.passes(self.change), "{self:?}");
		assert!(project.passes(self.script), "the change matters: {self:?}");
		assert_eq!(
			project.difference(&recorded),
			None,
			"needless rerun: {self:?}"
		);
	}

	fn recorded_in(&self, project: &Project) -> RecordedInput {
		assert!(project.passes(self.setup), "{self:?}");
		let trace = project.trace(&["-c", self.script]);
		assert_eq!(trace.unseen_list, [], "{self:?}");
		assert!(
			trace.modified_set.is_empty(),
			"{modified:?} {self:?}",
			modified = trace.modified_set
		);
		let recorded = project.recorded(&trace);
		assert_eq!(project.difference(&recorded), None, "{self:?}");
		recorded
	}
}

pub(crate) fn assert_refused(list: &[(&str, &str)]) {
	for (setup, script) in list {
		for project in Project::with_each_tracer() {
			assert!(project.passes(setup), "{setup}");
			let captured = project.traced(&["-c", script]);
			assert!(captured.passed(), "{script}: {captured:?}");
			let is_stored = project.read_trace().is_ok_and(|trace| {
				trace.modified_set.is_empty()
					&& trace.unseen_list.is_empty()
					&& project.try_recorded(&trace).is_ok()
			});
			assert!(!is_stored, "{script}");
		}
	}
}

pub(crate) fn assert_seen(list: &[Attack]) {
	for attack in list {
		for project in Project::with_each_tracer() {
			attack.assert_seen_in(&project);
		}
	}
}

pub(crate) fn assert_unmoved(list: &[Attack]) {
	for attack in list {
		for project in Project::with_each_tracer() {
			attack.assert_unmoved_in(&project);
		}
	}
}
