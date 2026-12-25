const PACKAGES: [&str; 4] = [
    "vendor/temporal/sdk/",
    "vendor/nesbot/carbon/",
    "vendor/internal/promise/",
    "vendor/react/promise/",
];

pub fn is_closed(file: &str) -> bool {
    PACKAGES.iter().any(|folder| file.starts_with(folder))
}
