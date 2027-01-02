use listener::Condition;

const ACTION_OF_SIGACTION: usize = 1;
const ALARM: u32 = 14;
const CHILD_ENDED: u32 = 17;
const COMES_BY_ITSELF_LIST: [u32; 3] = [CHILD_ENDED, URGENT, WINDOW_CHANGED];
const FILE_OPERATION_LIST: [u32; 5] = [8, 10, 15, 1024, 1026];
const FILE_OWNER_LIST: [u32; 2] = [0x8901, 0x8902];
pub(crate) const HANDLED_LIST: [u32; 12] = [
	HANG_UP,
	USER_1,
	USER_2,
	ALARM,
	TERMINATE,
	CHILD_ENDED,
	URGENT,
	TIME_LIMIT,
	VIRTUAL_ALARM,
	PROFILE,
	WINDOW_CHANGED,
	INPUT_READY,
];
const HANG_UP: u32 = 1;
const HIGHEST: u64 = 64;
const INPUT_READY: u32 = 29;
const KILL: u32 = 9;
pub(crate) const NEVER_ASKED_LIST: [u32; 5] =
	[NO_SIGNAL, KILL, CHILD_ENDED, URGENT, WINDOW_CHANGED];
const NO_SIGNAL: u32 = 0;
const OPERATION_OF_FILE: usize = 1;
const PROCESSOR_TIME: u32 = 0;
const PROFILE: u32 = 27;
const SIGNAL_OF_SIGACTION: usize = 0;
const STOP: u32 = 19;
const TERMINATE: u32 = 15;
const TIMER_LIST: [u32; 3] = [0, 1, 2];
const TIME_LIMIT: u32 = 24;
const URGENT: u32 = 23;
const USER_1: u32 = 10;
const USER_2: u32 = 12;
const VIRTUAL_ALARM: u32 = 26;
const WINDOW_CHANGED: u32 = 28;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Receiver {
	Descriptor,
	Process,
	Thread,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignalWay {
	Handled(usize),
	HandledOnce,
	Sent(usize, Receiver),
	SentAtLimit,
	SentAtLimitOf,
	SentByAlarm,
	SentByEvent,
	SentByFile,
	SentByOwner,
	SentByTimer,
}

impl SignalWay {
	pub(crate) const fn condition(self) -> Condition {
		match self {
			Self::Handled(_) | Self::HandledOnce => Condition::To {
				address: ACTION_OF_SIGACTION,
				argument: SIGNAL_OF_SIGACTION,
				value_list: &HANDLED_LIST,
			},
			Self::Sent(at, _) => Condition::UnlessOneOf {
				argument: at,
				value_list: &NEVER_ASKED_LIST,
			},
			Self::SentAtLimit => Condition::WhenOneOf {
				argument: 0,
				value_list: &[PROCESSOR_TIME],
			},
			Self::SentAtLimitOf => Condition::To {
				address: 2,
				argument: 1,
				value_list: &[PROCESSOR_TIME],
			},
			Self::SentByAlarm => Condition::UnlessOneOf {
				argument: 0,
				value_list: &[0],
			},
			Self::SentByEvent => Condition::Always,
			Self::SentByFile => Condition::WhenOneOf {
				argument: OPERATION_OF_FILE,
				value_list: &FILE_OPERATION_LIST,
			},
			Self::SentByOwner => Condition::WhenOneOf {
				argument: OPERATION_OF_FILE,
				value_list: &FILE_OWNER_LIST,
			},
			Self::SentByTimer => Condition::To {
				address: 1,
				argument: 0,
				value_list: &TIMER_LIST,
			},
		}
	}
}

#[must_use]
pub fn can_be_handled(signal: u64) -> bool {
	(1..=HIGHEST).contains(&signal) && ![KILL, STOP].map(u64::from).contains(&signal)
}

#[must_use]
pub fn comes_by_itself(signal: u64) -> bool {
	COMES_BY_ITSELF_LIST
		.iter()
		.any(|known| u64::from(*known) == signal)
}

#[must_use]
pub fn is_handler_told(signal: u64) -> bool {
	HANDLED_LIST.iter().any(|known| u64::from(*known) == signal)
}
