const PACKAGES: [&str; 5] = [
    "vendor/temporal/sdk/",
    "vendor/nesbot/carbon/",
    "vendor/ramsey/uuid/",
    "vendor/internal/promise/",
    "vendor/react/promise/",
];

pub fn is_closed(file: &str) -> bool {
    PACKAGES.iter().any(|folder| file.starts_with(folder))
}
