use ui::{Hue, Meaning, Theme, Weight, theme};

use crate::message::TEXT;

pub const THEME: Theme = theme![
	ui::THEME,
	(TEXT, Hue::Default, Weight::Regular, Meaning::Neutral),
];
