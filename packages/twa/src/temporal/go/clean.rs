const FORMAT_TEXT: &[&str] = &[
    "fmt.Append",
    "fmt.Appendf",
    "fmt.Appendln",
    "fmt.Errorf",
    "fmt.Sprint",
    "fmt.Sprintf",
    "fmt.Sprintln",
    "fmt.Sscan",
    "fmt.Sscanf",
    "fmt.Sscanln",
];

const HAVE_NO_EFFECT_ON_THE_RESULT: &[&str] = &[
    "(error).Error",
    "(fmt.Stringer).String",
    "(reflect.Value).Interface",
    "(*internal/godebug.Setting).Value",
    "(*sync.Pool).pinSlow",
];

const SORT_THE_KEYS: &[&str] = &[
    "slices.Sorted",
    "slices.SortedFunc",
    "slices.SortedStableFunc",
    "encoding/json.Marshal",
    "encoding/json.MarshalIndent",
    "(*encoding/json.Encoder).Encode",
    "encoding/pem.Encode",
    "(net/url.Values).Encode",
    "google.golang.org/protobuf/internal/order.RangeEntries",
    "google.golang.org/protobuf/internal/order.RangeFields",
];

const GIVE_THE_SAME_RESULT_IN_EACH_ORDER: &[&str] = &[
    "encoding/json.Unmarshal",
    "(*encoding/json.Decoder).Decode",
    "encoding/json/v2.Unmarshal",
    "encoding/json/v2.UnmarshalDecode",
    "encoding/json/v2.UnmarshalRead",
    "(net/url.Values).Clone",
    "maps.Copy",
    "maps.DeleteFunc",
    "maps.Equal",
    "maps.EqualFunc",
    "(*text/template.Template).Clone",
    "(*text/template.Template).Funcs",
    "(*text/template.Template).Parse",
    "(*html/template.escaper).arbitraryTemplate",
    "(*html/template.escaper).commit",
    "google.golang.org/protobuf/proto.CheckInitialized",
    "google.golang.org/protobuf/proto.checkInitialized",
    "google.golang.org/protobuf/proto.Clone",
    "google.golang.org/protobuf/proto.CloneOf",
    "google.golang.org/protobuf/proto.Equal",
    "google.golang.org/protobuf/proto.Merge",
    "google.golang.org/protobuf/proto.Size",
    "google.golang.org/protobuf/proto.Unmarshal",
    "google.golang.org/protobuf/types/known/structpb.NewStruct",
    "(*google.golang.org/protobuf/types/known/structpb.Struct).AsMap",
];

const CLEAN: [&[&str]; 4] = [
    FORMAT_TEXT,
    HAVE_NO_EFFECT_ON_THE_RESULT,
    SORT_THE_KEYS,
    GIVE_THE_SAME_RESULT_IN_EACH_ORDER,
];

pub fn is_clean(function: &str) -> bool {
    CLEAN.iter().any(|names| names.contains(&function))
}
