use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use plan::PlannedCheck;
use proc::ReportRowHandle;

use crate::check_end::CheckEnd;
use crate::check_log::written;
use crate::check_run::CheckRun;
use crate::kept_check::is_open;
use crate::row_end::RowTeller;
use crate::settled::settled_end;

pub(crate) type EndMap = BTreeMap<String, Rc<CheckEnd>>;

pub(crate) struct CheckBook<'run> {
	end_map: RefCell<EndMap>,
	row_map: RefCell<BTreeMap<String, Rc<ReportRowHandle<'run>>>>,
	run: &'run CheckRun<'run>,
	settled: &'run dyn Fn(&EndMap),
	teller: &'run RowTeller<'run>,
}

impl<'run> CheckBook<'run> {
	pub(crate) fn blocked_by(&self, planned: &PlannedCheck) -> Option<CheckEnd> {
		let end_map = self.end_map.borrow();
		planned.check.after_list.iter().find_map(|need| {
			let end = end_map.get(need)?;
			(end.is_failure() || end.is_not_run())
				.then(|| CheckEnd::not_run(&format!("after {need}")))
		})
	}

	pub(crate) fn end_map(&self) -> EndMap {
		self.end_map.borrow().clone()
	}

	pub(crate) fn new(
		run: &'run CheckRun<'run>,
		teller: &'run RowTeller<'run>,
		settled: &'run dyn Fn(&EndMap),
	) -> Self {
		Self {
			end_map: RefCell::default(),
			row_map: RefCell::default(),
			run,
			settled,
			teller,
		}
	}

	pub(crate) fn open(&self) {
		for planned in &self.run.opened.check_list {
			let name = &planned.check.name;
			let label = self.run.ref_name.label(name);
			if let Ok(row) = self.run.session.report_row(label) {
				drop(self.row_map.borrow_mut().insert(name.clone(), Rc::new(row)));
			}
		}
	}

	pub(crate) fn row(&self, name: &str) -> Option<Rc<ReportRowHandle<'run>>> {
		self.row_map.borrow().get(name).cloned()
	}

	pub(crate) fn settle(&self, planned: &PlannedCheck, end: CheckEnd) {
		let name = &planned.check.name;
		let memory = &self.run.memory;
		if end.is_failure() {
			self.run.cut.failed(memory.is_new_failure(planned, &end));
		}
		let logged = written(self.run, name, end);
		let row = self
			.row_map
			.borrow_mut()
			.remove(name)
			.and_then(Rc::into_inner);
		if let Some(ended_row) = row {
			self.teller.tell(ended_row, planned, &logged);
		}
		let kept = memory
			.keep_told(planned, &logged)
			.and_then(|()| memory.keep_last(name, &logged));
		if let Err(error) = kept {
			self.run.warn_cache(&error);
		}
		drop(
			self.end_map
				.borrow_mut()
				.insert(name.clone(), Rc::new(logged)),
		);
		(self.settled)(&self.end_map.borrow());
	}

	pub(crate) fn settle_kept(&self, planned: &PlannedCheck) {
		if let Some(end) = settled_end(self.run, planned) {
			self.settle(planned, end);
		}
	}

	pub(crate) fn settle_rest(&self) {
		for planned in &self.run.opened.check_list {
			if self.end_map.borrow().contains_key(&planned.check.name) {
				continue;
			}
			if !is_open(planned) {
				self.settle_kept(planned);
				continue;
			}
			let end = self
				.blocked_by(planned)
				.unwrap_or_else(|| CheckEnd::cut((0, 0)));
			self.settle(planned, end);
		}
	}

	pub(crate) fn started(&self, name: &str) {
		if let Some(row) = self.row_map.borrow().get(name) {
			row.started();
		}
	}
}
