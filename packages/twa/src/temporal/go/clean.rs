const CLEAN: [&str; 7] = [
    "(error).Error",
    "(*sync.Pool).pinSlow",
    "(fmt.Stringer).String",
    "google.golang.org/protobuf/proto.Clone",
    "slices.Sorted",
    "slices.SortedFunc",
    "slices.SortedStableFunc",
];

pub fn is_clean(function: &str) -> bool {
    CLEAN.contains(&function)
}
