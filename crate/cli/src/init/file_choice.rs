use toml::{Table, Value};

const LINE_END: char = '\n';
const LITERAL_SIGN: char = '\'';
const REGEX_KEY: &str = "regex";
const TAB: char = '\t';

pub(super) fn file_choice(glob_list: &[String], regex_list: &[String]) -> Value {
	let regex_iter = regex_list.iter().map(|regex| {
		Value::from(Table::from_iter([(
			REGEX_KEY.to_owned(),
			Value::from(regex.as_str()),
		)]))
	});
	glob_list
		.iter()
		.map(|glob| Value::from(glob.as_str()))
		.chain(regex_iter)
		.collect::<Vec<_>>()
		.into()
}

pub(super) fn value_text(value: &Value) -> String {
	match (value.as_array(), regex_of(value)) {
		(Some(list), _) => {
			let text_list: Vec<String> = list.iter().map(value_text).collect();
			format!("[{text}]", text = text_list.join(", "))
		}
		(None, Some(regex)) => format!("{{ {REGEX_KEY} = {text} }}", text = literal(regex)),
		(None, None) => value.to_string(),
	}
}

fn literal(text: &str) -> String {
	let is_plain = |letter: char| !letter.is_control() || letter == TAB;
	if text.contains(LITERAL_SIGN)
		|| !text
			.chars()
			.all(|letter| is_plain(letter) || letter == LINE_END)
	{
		Value::from(text).to_string()
	} else if text.contains(LINE_END) {
		format!("'''\n{text}'''")
	} else {
		format!("'{text}'")
	}
}

fn regex_of(value: &Value) -> Option<&str> {
	let table = value.as_table().filter(|table| table.len() == 1)?;
	table.get(REGEX_KEY)?.as_str()
}
