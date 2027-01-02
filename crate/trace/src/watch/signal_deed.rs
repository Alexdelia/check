use std::io;

use launcher::{Receiver, SignalWay};

use crate::watch::caller::{descriptor_of, number};
use crate::watch::interruption::SignalNews;
use crate::watch::memory::Memory;
use crate::watch::signal_receiver::{is_in_own_process_space, may_handle, process_behind};
use crate::watch::thread_status::process_of;

const ALARM: u64 = 14;
const DEFAULT: u64 = 0;
const EVENT_LENGTH: usize = 16;
const GOES_ON: u64 = 0x1000_0000;
const IGNORED: u64 = 1;
const INPUT_READY: u64 = 29;
const PROFILE: u64 = 27;
const REAL_TIMER: u64 = 0;
const SET_SIGNAL: u64 = 10;
const TIME_LIMIT: u64 = 24;
const VIRTUAL_ALARM: u64 = 26;
const VIRTUAL_TIMER: u64 = 1;

#[derive(Debug)]
pub(crate) struct SignalCaller<'memory> {
	pub argument_list: [u64; 6],
	pub is_short: bool,
	pub memory: &'memory mut Memory,
	pub thread: u32,
}

impl SignalCaller<'_> {
	fn argument(&self, at: usize) -> u64 {
		self.argument_list.get(at).copied().unwrap_or_default()
	}

	fn cutter(&self) -> SignalNews {
		SignalNews::CutsCalls {
			process: process_of(self.thread),
			signal: self.signal(0),
		}
	}

	fn event(&mut self) -> SignalNews {
		let address = self.argument(1);
		if address == 0 {
			return SignalNews::Sent(ALARM);
		}
		self.text(address, EVENT_LENGTH)
			.ok()
			.and_then(|found| Some(number(found.get(self.word_length()..)?.get(..4)?)))
			.map_or(SignalNews::SentUnknown, SignalNews::Sent)
	}

	fn handler(&mut self, flag_at: usize) -> Option<SignalNews> {
		let length = self.word_length();
		let address = self.argument(1);
		let text = self
			.text(address, flag_at.saturating_add(1).saturating_mul(length))
			.unwrap_or_default();
		let mut word_list = text.chunks_exact(length).map(number);
		let handler = word_list.next();
		let flag_set = word_list.nth(flag_at.saturating_sub(1));
		let is_harmless = matches!(handler, Some(DEFAULT | IGNORED))
			|| flag_set.is_some_and(|known| known & GOES_ON != 0);
		(!is_harmless).then(|| self.cutter())
	}

	pub(crate) fn news(&mut self, way: SignalWay) -> Option<SignalNews> {
		match way {
			SignalWay::Handled(flag_at) => self.handler(flag_at),
			SignalWay::HandledOnce => {
				let is_harmless = matches!(self.argument(1), DEFAULT | IGNORED);
				(!is_harmless).then(|| self.cutter())
			}
			SignalWay::Sent(at, receiver) => Some(self.sent(self.signal(at), receiver)),
			SignalWay::SentAtLimit | SignalWay::SentAtLimitOf => Some(SignalNews::Sent(TIME_LIMIT)),
			SignalWay::SentByAlarm => Some(SignalNews::Sent(ALARM)),
			SignalWay::SentByEvent => Some(self.event()),
			SignalWay::SentByFile => Some(SignalNews::Sent(self.signal_of_a_file())),
			SignalWay::SentByOwner => Some(SignalNews::Sent(INPUT_READY)),
			SignalWay::SentByTimer => Some(SignalNews::Sent(match self.signal(0) {
				REAL_TIMER => ALARM,
				VIRTUAL_TIMER => VIRTUAL_ALARM,
				_ => PROFILE,
			})),
		}
	}

	pub(crate) fn news_of_the_parent(&self) -> SignalNews {
		SignalNews::Sent(self.signal(1))
	}

	fn receiver(&self, receiver: Receiver) -> Option<u32> {
		if !is_in_own_process_space(self.thread) {
			return None;
		}
		let told = match receiver {
			Receiver::Descriptor => process_behind(self.thread, descriptor_of(self.argument(0)))?,
			Receiver::Process => descriptor_of(self.argument(0)),
			Receiver::Thread => descriptor_of(self.argument(1)),
		};
		u32::try_from(told).ok().filter(|number| *number > 0)
	}

	fn sent(&self, signal: u64, receiver: Receiver) -> SignalNews {
		if signal == PROFILE {
			return SignalNews::Sent(signal);
		}
		let process = self.receiver(receiver).map(process_of);
		process.filter(|known| !may_handle(*known, signal)).map_or(
			SignalNews::Sent(signal),
			|known| SignalNews::SentToNoHandler {
				process: known,
				signal,
			},
		)
	}

	fn signal(&self, at: usize) -> u64 {
		self.argument(at) & u64::from(u32::MAX)
	}

	fn signal_of_a_file(&self) -> u64 {
		if self.signal(1) == SET_SIGNAL && self.signal(2) != 0 {
			self.signal(2)
		} else {
			INPUT_READY
		}
	}

	fn text(&mut self, address: u64, length: usize) -> io::Result<Vec<u8>> {
		self.memory.whole(self.thread, address, length)
	}

	const fn word_length(&self) -> usize {
		if self.is_short {
			size_of::<u32>()
		} else {
			size_of::<u64>()
		}
	}
}
