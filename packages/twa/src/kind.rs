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
        }
    }
}
