#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    names: &'static str,
    except: &'static str,
    pub clean_with: Option<u32>,
}

pub const fn row(names: &'static str) -> Row {
    Row {
        names,
        except: "",
        clean_with: None,
    }
}

impl Row {
    pub const fn except(self, except: &'static str) -> Self {
        Self { except, ..self }
    }

    pub const fn clean_with(self, position: u32) -> Self {
        Self {
            clean_with: Some(position),
            ..self
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.names.split_whitespace()
    }

    pub fn exceptions(&self) -> impl Iterator<Item = &'static str> {
        self.except.split_whitespace()
    }

    pub fn has(&self, function: &str) -> bool {
        self.names().any(|name| covers(name, function))
            && !self.exceptions().any(|name| name == function)
    }
}

pub fn covers(name: &str, function: &str) -> bool {
    let Some((start, end)) = name.split_once('*') else {
        return name == function;
    };
    let rest = function.strip_prefix(start);
    let rest = rest.and_then(|rest| rest.strip_suffix(end));
    rest.is_some_and(|rest| !rest.contains("::"))
}
