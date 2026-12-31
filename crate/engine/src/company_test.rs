use std::pin::pin;
use std::task::{Context, Poll, Waker};

use crate::company::{Company, Visit};

fn arrived(company: &Company, is_alone: bool, is_writer: bool) -> Option<Visit<'_>> {
	let mut visit = pin!(company.visit(is_alone, is_writer));
	match visit.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
		Poll::Pending => None,
		Poll::Ready(guest) => Some(guest),
	}
}

#[test]
fn only_a_writer_that_ran_at_the_same_time_is_company() {
	let company = Company::default();
	let first = arrived(&company, false, true).unwrap();
	let reader = arrived(&company, false, false).unwrap();
	assert!(first.was_alone());
	assert!(!reader.was_alone());
	drop(reader);

	let second = arrived(&company, false, true).unwrap();
	assert!(!first.was_alone());
	assert!(!second.was_alone());
	drop(second);
	assert!(!first.was_alone());
	drop(first);

	assert!(arrived(&company, false, true).unwrap().was_alone());
	assert!(arrived(&company, false, false).unwrap().was_alone());
}

#[test]
fn who_wants_to_be_alone_waits_and_lets_nobody_in() {
	let company = Company::default();
	let beside = arrived(&company, false, true).unwrap();
	assert!(arrived(&company, true, true).is_none());
	drop(beside);

	let alone = arrived(&company, true, true).unwrap();
	assert!(arrived(&company, false, false).is_none());
	assert!(alone.was_alone());
	drop(alone);
	assert!(arrived(&company, false, true).is_some());
}
