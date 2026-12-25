use twa_ir::effect::{Effect, Throws};

const THROWN: &str = "JsonException";

#[derive(Debug, PartialEq, Eq)]
pub struct LastError {
    pub readers: &'static [&'static str],
    pub setters: &'static [&'static str],
}

pub const LAST_ERRORS: &[LastError] = &[
    LastError { readers: &["json_last_error", "json_last_error_msg"], setters: &["json_decode", "json_encode", "json_validate"] },
    LastError {
        readers: &["preg_last_error", "preg_last_error_msg"],
        setters: &[
            "preg_filter",
            "preg_grep",
            "preg_match",
            "preg_match_all",
            "preg_replace",
            "preg_replace_callback",
            "preg_replace_callback_array",
            "preg_split",
        ],
    },
    LastError { readers: &["error_get_last"], setters: &["error_clear_last"] },
    LastError { readers: &["libxml_get_errors", "libxml_get_last_error"], setters: &["libxml_clear_errors"] },
    LastError {
        readers: &["date_get_last_errors", "datetime::getlasterrors", "datetimeimmutable::getlasterrors"],
        setters: &[
            "date_create",
            "date_create_from_format",
            "date_create_immutable",
            "date_create_immutable_from_format",
            "date_modify",
            "datetime::__construct",
            "datetime::createfromformat",
            "datetime::modify",
            "datetimeimmutable::__construct",
            "datetimeimmutable::createfromformat",
            "datetimeimmutable::modify",
        ],
    },
];

impl LastError {
    pub fn is_read_by(&self, row: &str) -> bool {
        self.readers.iter().any(|reader| row.eq_ignore_ascii_case(reader))
    }

    pub fn is_set_by(&self, row: &str, effect: &Effect) -> bool {
        self.setters.iter().any(|setter| row.eq_ignore_ascii_case(setter)) && !throws_the_error(effect)
    }
}

fn throws_the_error(effect: &Effect) -> bool {
    matches!(&effect.throws, Throws::Classes(classes) if classes.iter().any(|class| &**class == THROWN))
}
