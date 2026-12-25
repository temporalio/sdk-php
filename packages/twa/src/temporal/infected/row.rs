use crate::php::CleanWith;

const GROUP: char = '*';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    names: &'static str,
    except: &'static str,
    pub clean_with: CleanWith,
}

pub const fn row(names: &'static str) -> Row {
    Row {
        names,
        except: "",
        clean_with: CleanWith {
            argument: None,
            absolute_date: false,
        },
    }
}

impl Row {
    pub const fn except(self, except: &'static str) -> Self {
        Self { except, ..self }
    }

    pub const fn clean_with(self, position: usize) -> Self {
        let clean_with = CleanWith {
            argument: Some(position),
            ..self.clean_with
        };
        Self { clean_with, ..self }
    }

    pub const fn clean_with_an_absolute_date(self) -> Self {
        let clean_with = CleanWith {
            absolute_date: true,
            ..self.clean_with
        };
        Self { clean_with, ..self }
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.names.split_whitespace()
    }

    pub fn exceptions(&self) -> impl Iterator<Item = &'static str> {
        self.except.split_whitespace()
    }
}

pub fn is_a_group(name: &str) -> bool {
    name.contains(GROUP)
}

pub fn covers(name: &str, function: &str) -> bool {
    let Some((start, end)) = name.split_once(GROUP) else {
        return name == function;
    };
    let rest = function.strip_prefix(start);
    let rest = rest.and_then(|rest| rest.strip_suffix(end));
    rest.is_some_and(|rest| !rest.contains("::"))
}
