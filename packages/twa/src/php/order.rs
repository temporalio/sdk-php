#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Order {
    List,
    Unknown,
}

const ORDERS: [(&str, Order); 15] = [
    ("sort", Order::List),
    ("rsort", Order::List),
    ("usort", Order::List),
    ("shuffle", Order::List),
    ("asort", Order::Unknown),
    ("arsort", Order::Unknown),
    ("uasort", Order::Unknown),
    ("ksort", Order::Unknown),
    ("krsort", Order::Unknown),
    ("uksort", Order::Unknown),
    ("natsort", Order::Unknown),
    ("natcasesort", Order::Unknown),
    ("array_splice", Order::Unknown),
    ("preg_match", Order::Unknown),
    ("preg_match_all", Order::Unknown),
];

pub(super) fn order(name: &str) -> Option<Order> {
    ORDERS.iter().find(|(other, _)| *other == name).map(|(_, order)| *order)
}
