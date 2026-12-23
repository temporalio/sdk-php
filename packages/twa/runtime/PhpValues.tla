---- MODULE PhpValues ----
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS Null, Opaque, Uninitialized

Initialized(value) == IF value = Uninitialized THEN Null ELSE value

Throwable(class, message, previous) == [class |-> class, message |-> message, previous |-> previous]

RECURSIVE InChain(_, _)
InChain(chain, error) == chain /= Null /\ (chain = error \/ InChain(chain.previous, error))

RECURSIVE Chained(_, _)
Chained(error, previous) ==
    IF Assert(~InChain(previous, error), "The model does not tell two equal exceptions apart.")
    THEN [error EXCEPT !.previous = IF @ = Null THEN previous ELSE Chained(@, previous)]
    ELSE error

Digits == {"-", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"}

IsText(key) == SubSeq(ToString(key), 1, 1) = "\""

IsKey(key) == ToString(key) \notin {ToString(Null), "TRUE", "FALSE"} /\ (IsText(key) => SubSeq(ToString(key), 2, 2) \notin Digits) /\ (IsText(key) \/ SubSeq(ToString(key), 1, 1) \in Digits)

Key(key) ==
    IF Assert(SubSeq(ToString(key), 1, 1) /= "[", "The model does not use an object as an array key. To check this code, give the option \"engine\": \"run\".")
       /\ Assert(IsKey(key), "PHP can change the type of the array key.")
    THEN key ELSE key

Same(left, right) == ToString(left) = ToString(right)

Text(value) ==
    LET shown == ToString(value) IN
    IF IsText(value) THEN value
    ELSE IF shown = "TRUE" THEN "1"
    ELSE IF shown \in {"FALSE", ToString(Null)} THEN ""
    ELSE IF Assert(SubSeq(shown, 1, 1) \in Digits, "The model does not convert this value to a string.") THEN shown ELSE shown

Entry(key, value) == [key |-> key, value |-> value]

Object(id) == [object |-> id]

RECURSIVE HasObject(_)
HasObject(value) ==
    LET first == SubSeq(ToString(value), 1, 1) IN
    IF first = "[" THEN DOMAIN value \cap {"object", "promise", "deferred", "scope"} /= {} \/ \E field \in DOMAIN value : HasObject(value[field])
    ELSE IF first = "<" THEN \E i \in DOMAIN value : HasObject(value[i])
    ELSE FALSE

Plain(value) ==
    IF Assert(~HasObject(value), "The model does not know the class of an object in this value. To check this code, give the option \"engine\": \"run\".") THEN value ELSE value

RECURSIVE Listed(_)
Listed(value) ==
    IF SubSeq(ToString(value), 1, 1) = "<"
    THEN \A i \in DOMAIN value : ToString(value[i].key) = ToString(i - 1) /\ Listed(value[i].value)
    ELSE TRUE

Created(value) ==
    IF Assert(HasObject(value), "The model does not give the object of a promise to a callback before the first yield of the promise. To check this code, give the option \"engine\": \"run\".") THEN value ELSE value

RECURSIVE Origin(_, _)
Origin(s, p) == IF s.promises[p].slots = <<>> THEN p ELSE Origin(s, s.promises[p].slots[1])

Decoded(value) ==
    IF Assert(Listed(Plain(value)), "The SDK gives an object in place of an array with keys from a side effect. To check this code, give the option \"engine\": \"run\".") THEN value ELSE value

List(values) == [i \in 1..Len(values) |-> Entry(i - 1, values[i])]

Values(array) == [i \in 1..Len(array) |-> array[i].value]

Keys(array) == [i \in 1..Len(array) |-> array[i].key]

ArrayValues(array) == List(Values(array))

ArrayKeys(array) == List(Keys(array))

Positions(array, key) == {i \in 1..Len(array) : ToString(array[i].key) = ToString(key)}

HasKey(array, key) == Positions(array, key) /= {}

Position(array, key) == CHOOSE i \in Positions(array, key) : TRUE

Get(array, key) == IF array /= Null /\ HasKey(array, key) THEN array[Position(array, key)].value ELSE Null

IsScalar(value) == ToString(value) = "TRUE" \/ SubSeq(ToString(value), 1, 1) \in Digits

Container(value) ==
    IF value = Null THEN <<>>
    ELSE IF Assert(SubSeq(ToString(value), 1, 1) = "<", "The model does not write into an element of a value that is not an array. To check this code, give the option \"engine\": \"run\".") THEN value ELSE value

Put(array, key, value) ==
    IF HasKey(array, key)
    THEN [array EXCEPT ![Position(array, key)].value = value]
    ELSE Append(array, Entry(key, value))

NextKey(array) ==
    LET keys == {array[i].key : i \in {i \in 1..Len(array) : ~IsText(array[i].key)}}
        largest == CHOOSE key \in keys : \A other \in keys : other <= key
    IN IF keys = {} THEN 0
       ELSE IF Assert(largest >= -1, "PHP 8.2 and PHP 8.3 give a different next key after a negative array key. To check this code, give the option \"engine\": \"run\".") THEN largest + 1 ELSE 0

Popped(array) ==
    LET rest == SubSeq(array, 1, Len(array) - 1)
        key == array[Len(array)].key
        next == IF ~IsText(key) /\ key = NextKey(array) - 1 THEN key ELSE NextKey(array)
    IN IF Assert(NextKey(rest) = next, "The model does not keep the next key of an array after array_pop() removes its largest key. To check this code, give the option \"engine\": \"run\".") THEN rest ELSE rest

Push(array, value) == Append(array, Entry(NextKey(array), value))

Without(array, key) == SelectSeq(array, LAMBDA entry : ToString(entry.key) /= ToString(key))

Largest == 2147483647
Magnitude(value) == IF value < 0 THEN -value ELSE value
Number(value) == IF value = Null THEN 0 ELSE value
Rank(value, other) == IF value = Null \/ other = Null THEN (IF value = Null \/ value = 0 THEN 0 ELSE 1) ELSE value
Plus(left, right, message) == IF Assert(IF right > 0 THEN left <= Largest - right ELSE left >= -Largest - right, message) THEN left + right ELSE 0
Minus(left, right, message) == Plus(left, -right, message)
Times(left, right, message) == IF Assert(left = 0 \/ Magnitude(right) <= Largest \div Magnitude(left), message) THEN left * right ELSE 0
RECURSIVE Sum(_, _)
Sum(array, message) == IF array = <<>> THEN 0 ELSE Plus(Head(array).value, Sum(Tail(array), message), message)

RECURSIVE Implode(_, _)
Implode(glue, strings) ==
    IF strings = <<>> THEN ""
    ELSE IF Len(strings) = 1 THEN Text(Head(strings))
    ELSE Text(Head(strings)) \o glue \o Implode(glue, Tail(strings))

RangeArray(from, to) ==
    IF from <= to
    THEN [i \in 1..(to - from + 1) |-> Entry(i - 1, from + i - 1)]
    ELSE [i \in 1..(from - to + 1) |-> Entry(i - 1, from - i + 1)]

RECURSIVE FillKeys(_, _)
FillKeys(keys, value) ==
    IF keys = <<>> THEN <<>>
    ELSE Put(FillKeys(SubSeq(keys, 1, Len(keys) - 1), value), Key(keys[Len(keys)].value), value)

Renumbered(array) ==
    [i \in 1..Len(array) |->
        IF IsText(array[i].key) THEN array[i] ELSE Entry(Cardinality({j \in 1..(i - 1) : ~IsText(array[j].key)}), array[i].value)]

Min(a, b) == IF a < b THEN a ELSE b

Max(a, b) == IF a > b THEN a ELSE b

Slice(array, offset, length) ==
    LET size == Len(array)
        start == IF offset < 0 THEN Max(0, size + offset) ELSE offset
        end == IF length < 0 THEN size + length ELSE Min(size, start + length)
    IN Renumbered(SubSeq(array, start + 1, end))

HandlersFinished(state) ==
    \A i \in 1..Len(state.scopes) : state.scopes[i].kind \in {"signal", "update"} => state.promises[state.scopes[i].promise].status /= "pending"

UpperLetters == "ABCDEFGHIJKLMNOPQRSTUVWXYZ"

LowerLetters == "abcdefghijklmnopqrstuvwxyz"

Replaced(char, from, to) ==
    IF \E i \in 1..Len(from) : SubSeq(from, i, i) = char
    THEN LET i == CHOOSE i \in 1..Len(from) : SubSeq(from, i, i) = char IN SubSeq(to, i, i)
    ELSE char

RECURSIVE Mapped(_, _, _)
Mapped(text, from, to) == IF Len(text) = 0 THEN "" ELSE Replaced(SubSeq(text, 1, 1), from, to) \o Mapped(SubSeq(text, 2, Len(text)), from, to)

ToLower(text) == Mapped(text, UpperLetters, LowerLetters)

ToUpper(text) == Mapped(text, LowerLetters, UpperLetters)

Blanks == {" ", "\t", "\n", "\r"}

RECURSIVE TrimStart(_)
TrimStart(text) == IF Len(text) > 0 /\ SubSeq(text, 1, 1) \in Blanks THEN TrimStart(SubSeq(text, 2, Len(text))) ELSE text

RECURSIVE TrimEnd(_)
TrimEnd(text) == IF Len(text) > 0 /\ SubSeq(text, Len(text), Len(text)) \in Blanks THEN TrimEnd(SubSeq(text, 1, Len(text) - 1)) ELSE text

ApplicationMessage(type, message, nonRetryable) ==
    IF nonRetryable THEN type \o ": " \o message \o "\n\nnonRetryable=true" ELSE TrimEnd(type \o ": " \o message)

Ascii == {" ", "!", "\"", "#", "$", "%", "&", "'", "(", ")", "*", "+", ",", "-", ".", "/", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
          ":", ";", "<", "=", ">", "?", "@", "[", "\\", "]", "^", "_", "`", "{", "|", "}", "~", "\t", "\n", "\r"}
          \cup {SubSeq(UpperLetters, i, i) : i \in 1..26} \cup {SubSeq(LowerLetters, i, i) : i \in 1..26}

Printable == Ascii \ {"\t", "\n", "\r", "\\"}

Unhandled(value) ==
    LET shown == ToString(value)
        known == IsText(value) \/ shown \in {"TRUE", "FALSE", ToString(Null)} \/ SubSeq(shown, 1, 1) \in Digits \cup {"<"}
    IN "Unhandled match case " \o
       (IF ~Assert(known /\ (IsText(value) => \A i \in 1..Len(value) : SubSeq(value, i, i) \in Printable),
                   "The model does not know the message of UnhandledMatchError for this value. To check this code, give the option \"engine\": \"run\".") THEN ""
        ELSE IF shown = ToString(Null) THEN "NULL"
        ELSE IF shown = "TRUE" THEN "true"
        ELSE IF shown = "FALSE" THEN "false"
        ELSE IF SubSeq(shown, 1, 1) = "<" THEN "of type array"
        ELSE IF IsText(value) THEN "'" \o (IF Len(value) > 15 THEN SubSeq(value, 1, 15) \o "..." ELSE value) \o "'"
        ELSE shown)

Trim(text) == IF Assert(\A i \in 1..Len(text) : SubSeq(text, i, i) \in Ascii, "The model does not trim a text that is not ASCII.") THEN TrimEnd(TrimStart(text)) ELSE text

ByteLength(text) == IF Assert(\A i \in 1..Len(text) : SubSeq(text, i, i) \in Ascii, "The model does not count the bytes of a text that is not ASCII.") THEN Len(text) ELSE 0

Contains(text, part) == Len(part) = 0 \/ \E i \in 0..(Len(text) - Len(part)) : SubSeq(text, i + 1, i + Len(part)) = part

StartsWith(text, part) == Len(part) <= Len(text) /\ SubSeq(text, 1, Len(part)) = part

RECURSIVE Merged(_, _)
Merged(array, other) ==
    IF other = <<>> THEN Renumbered(array)
    ELSE LET entry == Head(other) IN Merged(IF IsText(entry.key) THEN Put(array, entry.key, entry.value) ELSE Append(array, entry), Tail(other))
====
