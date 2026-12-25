use interpreter::value::{Array, Key, Slot, Value, cell};
use std::rc::Rc;

const TEXTS: [&[u8]; 36] = [
    b"",
    b"0",
    b"1",
    b"abc",
    b"ABC z",
    b"12",
    b" 12 ",
    b"12abc",
    b"1.5",
    b"1e3",
    b"-0",
    b"\0x",
    b"a\0b",
    b"it's",
    b"back\\slash",
    "\u{fc}n\u{ef}".as_bytes(),
    b"\x80\xff",
    b"a long text that has more than fifteen symbols",
    b".5",
    b"1.",
    b"9223372036854775807",
    b"9223372036854775808",
    b"-9223372036854775808",
    b"0x1A",
    b"  ",
    b"a\nb",
    b"%d",
    b"+7",
    b"-3",
    b"007",
    b"z",
    b"9",
    b"1e400",
    b"-1.5e-7",
    b"1e5x",
    b"\"$x\"",
];
const INTS: [i64; 16] = [0, 1, -1, 2, 3, 7, 10, 42, 255, 256, -256, 1000, 1_000_000, i64::MAX, i64::MIN, i64::MIN + 1];
const FLOATS: [f64; 30] = [
    0.0,
    -0.0,
    1.0,
    -1.0,
    0.5,
    1.5,
    2.5,
    0.1,
    0.2,
    1e14,
    1e15,
    1e16,
    1e17,
    1e18,
    123_456_789_012_345.67,
    1e-4,
    1e-5,
    1.5e-7,
    1e100,
    1e300,
    5e-324,
    f64::MAX,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
    9_223_372_036_854_775_808.0,
    1e25,
    -2.75,
    99.999_999_9,
    0.300_000_000_000_000_04,
];
const NAMES: [&[u8]; 9] = [b"strlen", b"gettype", b"strtoupper", b"ORD", b"no_function", b"A::b", b"::b", b"count", b"is_null"];
const CONSTANTS: [&[u8]; 8] = [b"X", b"Y", b"x", b"Space\\Name", b"A::B", b"no", b"", b"with space"];

pub struct Random(u64);

impl Random {
    pub fn new() -> Self {
        Self(0x9E37_79B9_7F4A_7C15)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;

        self.0
    }

    pub fn below(&mut self, limit: usize) -> usize {
        ((self.next() >> 11) % limit as u64) as usize
    }

    pub fn one<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

pub struct Sample {
    before: String,
    code: String,
    after: String,
    pub value: Value,
}

impl Sample {
    fn new(code: String, value: Value) -> Self {
        Self { before: String::new(), code, after: String::new(), value }
    }

    pub fn setup(&self, name: &str) -> String {
        format!("{}{name} = {};{}", self.before, self.code, self.after.replace("$it", name))
    }
}

fn literal(text: &[u8]) -> String {
    let bytes: String = text.iter().map(|byte| if byte.is_ascii_alphanumeric() { char::from(*byte).to_string() } else { format!("\\x{byte:02x}") }).collect();

    format!("\"{bytes}\"")
}

fn text(content: &[u8]) -> Sample {
    Sample::new(literal(content), Value::Text(content.into()))
}

fn int(number: i64) -> Sample {
    Sample::new(if number == i64::MIN { "PHP_INT_MIN".into() } else { number.to_string() }, Value::Int(number))
}

fn float(number: f64) -> Sample {
    Sample::new(format!("unpack('E', {})[1]", literal(&number.to_be_bytes())), Value::Float(number))
}

fn any_int(random: &mut Random) -> Sample {
    match random.below(3) {
        0 => int(random.next() as i64),
        1 => int(random.below(20) as i64 - 6),
        _ => int(random.one(&INTS)),
    }
}

fn any_float(random: &mut Random) -> Sample {
    match random.below(3) {
        0 => float(random.one(&FLOATS)),
        1 => float(f64::from_bits(random.next())),
        _ => float(random.below(1_000_000) as f64 / 10_f64.powi(random.below(9) as i32) - 50.0),
    }
}

fn scalar(random: &mut Random) -> Sample {
    match random.below(8) {
        0 => Sample::new("null".into(), Value::Null),
        1 => flag(random),
        2 | 3 => any_int(random),
        4 | 5 => any_float(random),
        _ => text(random.one(&TEXTS)),
    }
}

fn flag(random: &mut Random) -> Sample {
    let flag = random.below(2) == 0;

    Sample::new(flag.to_string(), Value::Bool(flag))
}

fn array(random: &mut Random, depth: usize) -> Sample {
    let mut items = Array::default();
    let mut codes = vec![];
    for _ in 0..random.below(5) {
        let item = if depth > 0 && random.below(4) == 0 { array(random, depth - 1) } else { scalar(random) };
        match random.below(4) {
            0 => {
                let key = random.one(&TEXTS);
                items.insert(Key::text(key), Slot::Value(item.value));
                codes.push(format!("{} => {}", literal(key), item.code));
            }
            1 => {
                let key = random.below(30) as i64 - 12;
                items.insert(Key::Int(key), Slot::Value(item.value));
                codes.push(format!("{key} => {}", item.code));
            }
            _ => {
                if items.push(Slot::Value(item.value)) {
                    codes.push(item.code);
                }
            }
        }
    }

    Sample::new(format!("[{}]", codes.join(", ")), items.into())
}

fn moved(random: &mut Random) -> Sample {
    let mut sample = array(random, 1);
    let Value::Array(items) = &mut sample.value else { return sample };
    let steps = random.below(4);
    let items = Rc::make_mut(items);
    items.position = steps.min(items.items.len());
    sample.after = " next($it);".repeat(steps);

    sample
}

fn linked(random: &mut Random) -> Sample {
    let Sample { code, value, .. } = scalar(random);
    let shared = cell(value);
    let inner: Array = [Value::Int(1)].into_iter().collect();
    let itself = cell(inner.into());
    let mut items = Array::default();
    items.push(Slot::Reference(shared.clone()));
    items.insert(Key::text(b"k"), Slot::Reference(shared.clone()));
    let is_recursive = random.below(2) == 0;
    if is_recursive {
        let Value::Array(array) = &mut *itself.borrow_mut() else { unreachable!() };
        Rc::make_mut(array).push(Slot::Reference(itself.clone()));
    }
    items.push(Slot::Reference(itself.clone()));
    let recursion = if is_recursive { "$s[] = &$s; " } else { "" };

    Sample {
        before: format!("$x = {code}; $s = [1]; {recursion}"),
        code: "[&$x, 'k' => &$x, &$s]".into(),
        after: " unset($x, $s);".into(),
        value: items.into(),
    }
}

fn any(random: &mut Random) -> Sample {
    match random.below(6) {
        0 | 1 => array(random, 2),
        2 => linked(random),
        _ => scalar(random),
    }
}

fn format_text(random: &mut Random) -> Sample {
    let mut format = vec![];
    for _ in 0..=random.below(3) {
        format.extend_from_slice(random.one(&[b"" as &[u8], b"a ", b"%%", b"|"]));
        format.push(b'%');
        format.extend_from_slice(random.one(&[b"" as &[u8], b"", b"", b"", b"1$", b"2$", b"0$", b"9$"]));
        for _ in 0..random.below(3) {
            format.extend_from_slice(random.one(&[b"0" as &[u8], b"-", b"+", b" ", b"'*", b"'x"]));
        }
        format.extend_from_slice(random.one(&[b"" as &[u8], b"", b"1", b"8", b"20", b"*", b"3000000000"]));
        format.extend_from_slice(random.one(&[b"" as &[u8], b"", b"", b".0", b".2", b".10", b".60", b".*", b"."]));
        format.extend_from_slice(random.one(&[
            b"s" as &[u8],
            b"s",
            b"d",
            b"d",
            b"u",
            b"f",
            b"F",
            b"e",
            b"E",
            b"g",
            b"G",
            b"h",
            b"H",
            b"c",
            b"x",
            b"X",
            b"o",
            b"b",
            b"ld",
            b"y",
            b"",
            b"%",
        ]));
    }

    text(&format)
}

fn small(random: &mut Random) -> Sample {
    match random.below(8) {
        0 => text(random.one(&[b"a" as &[u8], b"z", b"M", b"5", b"0", b"", b"ab", b"12", b"3.5", b"4x", b"\xff"])),
        1 => float(random.one(&[0.5, 1.0, 2.5, -3.0, 10.1, 0.1, 7.9, f64::INFINITY, f64::NAN, 1e300])),
        2 => text(random.one(&[b"a" as &[u8], b"b", b"y", b"A", b"9"])),
        3 => random_other(random),
        _ => int(random.below(24) as i64 - 8),
    }
}

fn random_other(random: &mut Random) -> Sample {
    match random.below(4) {
        0 => Sample::new("null".into(), Value::Null),
        1 => array(random, 0),
        2 => flag(random),
        _ => int(random.one(&[i64::MAX, i64::MIN])),
    }
}

fn callback(random: &mut Random) -> Sample {
    match random.below(6) {
        0 => scalar(random),
        1 => Sample::new("['A', 'b']".into(), [Value::from("A"), Value::from("b")].into_iter().collect::<Array>().into()),
        2 => array(random, 0),
        _ => text(random.one(&NAMES)),
    }
}

fn is_large(value: &Value) -> bool {
    match value {
        Value::Int(number) => *number > 1000,
        Value::Float(number) => *number > 1000.0,
        Value::Text(text) => text.len() > 4,
        _ => false,
    }
}

pub fn arguments(random: &mut Random, name: &str) -> Vec<Sample> {
    let mut samples = match name {
        "echo" => return vec![scalar(random)],
        "var_dump" => return (0..=random.below(3)).map(|_| any(random)).collect(),
        "print_r" | "var_export" => vec![any(random), flag(random)],
        "printf" | "sprintf" => {
            return std::iter::once(format_text(random))
                .chain((0..random.below(5)).map(|_| if random.below(9) == 0 { array(random, 0) } else { scalar(random) }).collect::<Vec<_>>())
                .collect();
        }
        "count" => vec![any(random), int(random.below(4) as i64)],
        "str_repeat" => vec![scalar(random), small(random)],
        "array_key_exists" => vec![any(random), array(random, 1)],
        "array_slice" => vec![array(random, 1), int(random.below(9) as i64 - 4), small(random), flag(random)],
        "array_push" | "array_unshift" => vec![moved(random), any(random), scalar(random)],
        "array_pop" | "array_shift" | "reset" | "key" | "current" => vec![moved(random)],
        "range" => vec![small(random), small(random), small(random)],
        "error_reporting" => vec![any_int(random)],
        "define" => vec![text(random.one(&CONSTANTS)), any(random), flag(random)],
        "defined" | "constant" => vec![text(random.one(&CONSTANTS))],
        "call_user_func" => vec![callback(random), any(random), scalar(random)],
        "call_user_func_array" => vec![callback(random), Sample::new("[]".into(), Array::default().into())],
        "is_callable" => vec![callback(random), flag(random), int(0)],
        "array_map" => vec![callback(random), array(random, 1), array(random, 1), array(random, 1)],
        "trigger_error" => vec![text(random.one(&TEXTS)), int(random.one(&[256, 512, 1024, 16384, 1, 0, 8192]))],
        "func_get_arg" => vec![any_int(random)],
        "func_get_args" | "func_num_args" => vec![],
        _ => vec![any(random)],
    };
    if name == "call_user_func_array" && random.below(4) > 0 {
        let item = scalar(random);
        samples[1] = Sample::new(format!("[{}]", item.code), [item.value].into_iter().collect::<Array>().into());
    }
    if random.below(5) == 0 {
        let index = random.below(samples.len() + 1);
        let other = any(random);
        if index < samples.len() {
            samples[index] = other;
        } else {
            samples.push(other);
        }
    }
    if random.below(4) == 0 {
        samples.truncate(random.below(samples.len() + 1));
    }
    if name == "str_repeat" && samples.get(1).is_some_and(|times| is_large(&times.value)) {
        samples[1] = int(5);
    }

    samples
}
