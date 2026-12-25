#[derive(PartialEq, Eq)]
pub(super) struct Tree {
    pub names: Vec<(String, String)>,
    pub ending: Ending,
}

#[derive(PartialEq, Eq)]
pub(super) enum Ending {
    Jump { state: String, next: String },
    Choice { condition: String, then: Box<Tree>, otherwise: Box<Tree> },
    Record(String),
    Guess { value: String, index: usize, answer: String, then: Box<Tree> },
}

impl Tree {
    pub fn choice(names: Vec<(String, String)>, condition: String, then: Self, otherwise: Self) -> Self {
        if names.is_empty() && then == otherwise {
            return then;
        }
        let ending = match (then, otherwise) {
            (
                Self { names: first, ending: Ending::Jump { state, next: then } },
                Self { names: second, ending: Ending::Jump { state: other, next: otherwise } },
            ) if first.is_empty() && second.is_empty() && state == other => {
                Ending::Jump { state, next: format!("(IF {condition} THEN {then} ELSE {otherwise})") }
            }
            (then, otherwise) => Ending::Choice { condition, then: then.into(), otherwise: otherwise.into() },
        };

        Self { names, ending }
    }

    pub fn text(&self, indent: usize) -> String {
        let space = " ".repeat(indent);
        let ending = self.ending.text(indent);
        if self.names.is_empty() {
            return ending;
        }
        let names: Vec<_> = self.names.iter().map(|(name, value)| format!("{name} == {value}")).collect();

        format!("LET {}\n{space}IN {ending}", names.join(&format!("\n{space}    ")))
    }
}

impl Ending {
    fn text(&self, indent: usize) -> String {
        match self {
            Self::Jump { state, next } => format!("[do |-> \"jump\", state |-> {state}, next |-> {next}]"),
            Self::Choice { condition, then, otherwise } => {
                let space = " ".repeat(indent + 4);
                let part = |tree: &Tree| tree.text(indent + 9);

                format!("IF {condition}\n{space}THEN {}\n{space}ELSE {}", part(then), part(otherwise))
            }
            Self::Record(record) => record.clone(),
            Self::Guess { value, index, answer, then } => {
                let space = " ".repeat(indent + 4);

                format!("Guessed({value}, {index}, given, LAMBDA {answer} :\n{space}{})", then.text(indent + 4))
            }
        }
    }
}
