#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Time,
    Random,
    Identifier,
    Host,
    File,
    Network,
    Database,
    Process,
    Wait,
    SharedState,
    StaticState,
    Output,
    Scheduler,
    Order,
    NotForWorkflows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Infection {
    pub kind: Kind,
    pub verb: &'static str,
}

impl Infection {
    pub const fn of_a_call(kind: Kind) -> Self {
        let verb = "calls";
        Self { kind, verb }
    }

    pub const fn of_a_variable(kind: Kind) -> Self {
        let verb = "reads";
        Self { kind, verb }
    }

    pub const fn of_a_construct(kind: Kind) -> Self {
        let verb = "runs";
        Self { kind, verb }
    }
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Time => "time",
            Self::Random => "random numbers",
            Self::Identifier => "identifiers",
            Self::Host => "the host",
            Self::File => "files",
            Self::Network => "the network",
            Self::Database => "databases",
            Self::Process => "processes",
            Self::Wait => "waiting",
            Self::SharedState => "shared state of the process",
            Self::StaticState => "static state",
            Self::Output => "output",
            Self::Scheduler => "the Go scheduler",
            Self::Order => "random order",
            Self::NotForWorkflows => "not for workflows",
        }
    }
}
