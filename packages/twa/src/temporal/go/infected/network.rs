use crate::temporal::infected::{Row, row};

pub const ROWS: &[(&str, Row)] = &[
    (
        "net",
        row("Dial* Listen* Lookup* ResolveIPAddr ResolveTCPAddr ResolveUDPAddr"),
    ),
    ("net.Dialer", row("Dial*")),
    ("net.ListenConfig", row("Listen*")),
    ("net.Resolver", row("Lookup*")),
    (
        "net/http",
        row("Get Head ListenAndServe* Post PostForm Serve ServeTLS"),
    ),
    ("net/http.Client", row("Do Get Head Post PostForm")),
];
