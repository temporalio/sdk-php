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
    Output,
}
