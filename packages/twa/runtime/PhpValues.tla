---- MODULE PhpValues ----
EXTENDS Values

CONSTANT Uninitialized

Initialized(value) == IF value = Uninitialized THEN Null ELSE value

IsUnknown(error, doubt) == error \notin {Null, Opaque} /\ doubt \in DOMAIN error

Detail(error, name) == IF name \in DOMAIN error THEN error[name] ELSE Opaque

OriginalMessage(error) ==
    IF "originalMessage" \in DOMAIN error THEN error.originalMessage
    ELSE IF error.class \in {"ActivityFailure", "ChildWorkflowFailure"} THEN ""
    ELSE IF error.class \in {"CanceledFailure", "NexusOperationFailure"} THEN error.message
    ELSE Opaque

CauseMessage(error, failures) ==
    IF error.previous \in {Null, Opaque} THEN Opaque
    ELSE IF error.previous.class \in failures THEN Detail(error.previous, "text")
    ELSE error.previous.message

KnownResult(value, getter) ==
    IF Assert(value /= Opaque, "The model does not know the result of " \o getter \o "() of this exception.")
    THEN value ELSE Null

NoMethod(error, method) ==
    IF error = Null THEN "Call to a member function " \o method \o "() on null"
    ELSE "Call to undefined method " \o (IF error.class = "HandlerException" THEN "Temporal\\Nexus\\Exception\\" ELSE "Temporal\\Exception\\Failure\\") \o error.class \o "::" \o method \o "()"

Noticed(s, choice) ==
    [s EXCEPT !.guessed = TRUE, !.choices = IF \E i \in DOMAIN @ : ToString(@[i]) = ToString(choice) THEN @ ELSE Append(@, choice)]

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
    IF Assert(SubSeq(ToString(key), 1, 1) /= "[", "The model does not use an object as an array key.")
       /\ Assert(IsKey(key), "PHP can change the type of the array key.")
    THEN key ELSE key

Text(value) ==
    LET shown == ToString(value) IN
    IF IsText(value) THEN value
    ELSE IF shown = "TRUE" THEN "1"
    ELSE IF shown \in {"FALSE", ToString(Null)} THEN ""
    ELSE IF Assert(SubSeq(shown, 1, 1) \in Digits, "The model does not convert this value to a string.") THEN shown ELSE shown

Truth(value) ==
    IF Assert(ToString(value) /= ToString(Opaque), "The model does not know the value of this condition.")
    THEN ToString(value) \notin {ToString(Null), "FALSE", "0", "\"\"", "\"0\"", "<<>>"}
    ELSE FALSE

HasType(value, test) ==
    LET shown == ToString(value)
        first == SubSeq(shown, 1, 1)
    IN IF Assert(shown /= ToString(Opaque), "The model does not know the type of this value.")
       THEN CASE test = "is_string" -> first = "\""
              [] test = "is_array" -> first = "<"
              [] test = "is_int" -> first \in Digits
              [] test = "is_bool" -> shown \in {"TRUE", "FALSE"}
       ELSE FALSE

LooselySame(left, right) ==
    LET first == ToString(left)
        second == ToString(right)
        null == ToString(Null)
        message == "The model does not compare these values with ==."
        isBool(shown) == shown \in {"TRUE", "FALSE"}
        isNumber(shown) == SubSeq(shown, 1, 1) \in Digits
        isText(shown) == SubSeq(shown, 1, 1) = "\""
        canBeNumber(shown) == isNumber(shown) \/ SubSeq(shown, 2, 2) \in Digits \cup {"+", ".", " ", "\t", "\n", "\r", "\\"}
        isKnown(shown) == isBool(shown) \/ shown = null \/ isNumber(shown) \/ isText(shown)
    IN IF ~Assert(isKnown(first) /\ isKnown(second), message) THEN FALSE
       ELSE IF first = second THEN TRUE
       ELSE IF isBool(first) \/ isBool(second) THEN Truth(left) = Truth(right)
       ELSE IF null \in {first, second} THEN {first, second} \ {null} \subseteq {"\"\"", "0"}
       ELSE ~Assert((isNumber(first) /\ isNumber(second)) \/ ~canBeNumber(first) \/ ~canBeNumber(second), message)

Entry(key, value) == [key |-> key, value |-> value]

Object(id) == [object |-> id]

RECURSIVE HasObject(_)
HasObject(value) ==
    LET first == SubSeq(ToString(value), 1, 1) IN
    IF first = "[" THEN DOMAIN value \cap {"object", "promise", "deferred", "scope"} /= {} \/ \E field \in DOMAIN value : HasObject(value[field])
    ELSE IF first = "<" THEN \E i \in DOMAIN value : HasObject(value[i])
    ELSE FALSE

Plain(value) ==
    IF Assert(~HasObject(value), "The model does not know the class of an object in this value.") THEN value ELSE value

RECURSIVE Listed(_)
Listed(value) ==
    IF SubSeq(ToString(value), 1, 1) = "<"
    THEN \A i \in DOMAIN value : ToString(value[i].key) = ToString(i - 1) /\ Listed(value[i].value)
    ELSE TRUE

Created(value) ==
    IF Assert(HasObject(value), "The model does not give the object of a promise to a callback before the first yield of the promise.") THEN value ELSE value

RECURSIVE Origin(_, _)
Origin(s, p) == IF s.promises[p].slots = <<>> THEN p ELSE Origin(s, s.promises[p].slots[1].promise)

Decoded(value) ==
    IF Assert(Listed(Plain(value)), "The SDK gives an object in place of an array with keys from a side effect.") THEN value ELSE value

List(values) == [i \in 1..Len(values) |-> Entry(i - 1, values[i])]

Values(array) == [i \in 1..Len(array) |-> array[i].value]

Keys(array) == [i \in 1..Len(array) |-> array[i].key]

ArrayValues(array) == List(Values(array))

ArrayKeys(array) == List(Keys(array))

FirstKey(array) == IF array = <<>> THEN Null ELSE array[1].key

LastKey(array) == IF array = <<>> THEN Null ELSE array[Len(array)].key

IsList(array) == \A i \in 1..Len(array) : ~IsText(array[i].key) /\ array[i].key = i - 1

Positions(array, key) == {i \in 1..Len(array) : ToString(array[i].key) = ToString(key)}

HasKey(array, key) == Positions(array, key) /= {}

Position(array, key) == CHOOSE i \in Positions(array, key) : TRUE

Get(array, key) == IF array /= Null /\ HasKey(array, key) THEN array[Position(array, key)].value ELSE Null

IsScalar(value) == ToString(value) = "TRUE" \/ SubSeq(ToString(value), 1, 1) \in Digits

Container(value) ==
    IF value = Null THEN <<>>
    ELSE IF Assert(SubSeq(ToString(value), 1, 1) = "<", "The model does not write into an element of a value that is not an array.") THEN value ELSE value

Put(array, key, value) ==
    IF HasKey(array, key)
    THEN [array EXCEPT ![Position(array, key)].value = value]
    ELSE Append(array, Entry(key, value))

NextKey(array) ==
    LET keys == {array[i].key : i \in {i \in 1..Len(array) : ~IsText(array[i].key)}}
        largest == CHOOSE key \in keys : \A other \in keys : other <= key
    IN IF keys = {} THEN 0
       ELSE IF Assert(largest >= -1, "PHP 8.2 and PHP 8.3 give a different next key after a negative array key.") THEN largest + 1 ELSE 0

Popped(array) ==
    LET rest == SubSeq(array, 1, Len(array) - 1)
        key == array[Len(array)].key
        next == IF ~IsText(key) /\ key = NextKey(array) - 1 THEN key ELSE NextKey(array)
    IN IF array = <<>> THEN <<>>
       ELSE IF Assert(NextKey(rest) = next, "The model does not keep the next key of an array after array_pop() removes its largest key.") THEN rest ELSE rest

Push(array, value) == Append(array, Entry(NextKey(array), value))

Without(array, key) == SelectSeq(array, LAMBDA entry : ToString(entry.key) /= ToString(key))

Largest == 2147483647
Magnitude(value) == IF value < 0 THEN -value ELSE value
Number(value) == IF value = Null THEN 0 ELSE value
Rank(value, other) == IF value = Null \/ other = Null THEN (IF value = Null \/ value = 0 THEN 0 ELSE 1) ELSE value
Plus(left, right, message) == IF Assert(IF right > 0 THEN left <= Largest - right ELSE left >= -Largest - right, message) THEN left + right ELSE 0
Minus(left, right, message) == Plus(left, -right, message)
Times(left, right, message) == IF Assert(left = 0 \/ Magnitude(right) <= Largest \div Magnitude(left), message) THEN left * right ELSE 0
RECURSIVE Power(_, _, _)
Power(base, exponent, message) ==
    IF exponent = 0 THEN 1
    ELSE IF Assert(exponent > 0, "PHP gives a float for a negative exponent.")
    THEN Times(base, Power(base, exponent - 1, message), message)
    ELSE 0
Remainder(left, right) == IF left < 0 THEN -(Magnitude(left) % Magnitude(right)) ELSE left % Magnitude(right)
RECURSIVE BitAnd(_, _)
BitAnd(left, right) ==
    IF left = 0 \/ right = 0 THEN 0
    ELSE IF left = -1 THEN right
    ELSE IF right = -1 THEN left
    ELSE 2 * BitAnd(left \div 2, right \div 2) + (left % 2) * (right % 2)
BitOr(left, right) == (left - BitAnd(left, right)) + right
BitXor(left, right) == (left - BitAnd(left, right)) + (right - BitAnd(left, right))
ShiftLeft(value, count, message) == IF value = 0 THEN 0 ELSE Times(value, Power(2, count, message), message)
ShiftRight(value, count) == IF count > 30 THEN (IF value < 0 THEN -1 ELSE 0) ELSE value \div 2^count
Comparison(left, right) == IF left < right THEN -1 ELSE IF left > right THEN 1 ELSE 0
Renumbered(array) ==
    [i \in 1..Len(array) |->
        IF IsText(array[i].key) THEN array[i] ELSE Entry(Cardinality({j \in 1..(i - 1) : ~IsText(array[j].key)}), array[i].value)]

ShiftedArray(array) == IF array = <<>> THEN <<>> ELSE Renumbered(Tail(array))

ReversedArray(array) == Renumbered([i \in 1..Len(array) |-> array[Len(array) + 1 - i]])

UnorderedArray(array) == [i \in 1..Len(array) |-> Entry(i - 1, Opaque)]

Min(a, b) == IF a < b THEN a ELSE b

Max(a, b) == IF a > b THEN a ELSE b

RunningHandlers(state) == {i \in 1..Len(state.scopes) : state.scopes[i].kind \in {"signal", "update"} /\ state.promises[state.scopes[i].promise].status = "pending"}

HandlersFinished(state) == RunningHandlers(state) = {}

HandlersAreInterrupted(state) == ~(RunningHandlers(state) \subseteq (IF "abandoned" \in DOMAIN state THEN state.abandoned.scopes ELSE {}))

UpperLetters == "ABCDEFGHIJKLMNOPQRSTUVWXYZ"

LowerLetters == "abcdefghijklmnopqrstuvwxyz"

Blanks == {" ", "\t", "\n", "\r"}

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
                   "The model does not know the message of UnhandledMatchError for this value.") THEN ""
        ELSE IF shown = ToString(Null) THEN "NULL"
        ELSE IF shown = "TRUE" THEN "true"
        ELSE IF shown = "FALSE" THEN "false"
        ELSE IF SubSeq(shown, 1, 1) = "<" THEN "of type array"
        ELSE IF IsText(value) THEN "'" \o (IF Len(value) > 15 THEN SubSeq(value, 1, 15) \o "..." ELSE value) \o "'"
        ELSE shown)

NumberSpaces == {" ", "\t", "\n", "\r", "\f"}

RECURSIVE Unspaced(_)
Unspaced(text) == IF Len(text) > 0 /\ SubSeq(text, 1, 1) \in NumberSpaces THEN Unspaced(SubSeq(text, 2, Len(text))) ELSE text

RECURSIVE DigitCount(_, _)
DigitCount(text, count) == IF count < Len(text) /\ SubSeq(text, count + 1, count + 1) \in Digits \ {"-"} THEN DigitCount(text, count + 1) ELSE count

RECURSIVE NumberOf(_, _)
NumberOf(text, count) ==
    IF count = 0 THEN 0 ELSE 10 * NumberOf(text, count - 1) + (CHOOSE digit \in 0..9 : ToString(digit) = SubSeq(text, count, count))

RECURSIVE Unpadded(_)
Unpadded(digits) == IF Len(digits) > 0 /\ SubSeq(digits, 1, 1) = "0" THEN Unpadded(SubSeq(digits, 2, Len(digits))) ELSE digits

HasSymbol(text, position, symbols) == position <= Len(text) /\ SubSeq(text, position, position) \in symbols

ToInteger(text) ==
    LET number == Unspaced(text)
        body == IF HasSymbol(number, 1, {"-", "+"}) THEN SubSeq(number, 2, Len(number)) ELSE number
        whole == DigitCount(body, 0)
        dotted == HasSymbol(body, whole + 1, {"."})
        end == IF dotted THEN DigitCount(body, whole + 1) ELSE whole
        digits == SubSeq(body, 1, whole) \o (IF dotted THEN SubSeq(body, whole + 2, end) ELSE "")
        marked == digits /= "" /\ HasSymbol(body, end + 1, {"e", "E"})
        before == IF HasSymbol(body, end + 2, {"-", "+"}) THEN end + 2 ELSE end + 1
        scale == IF marked THEN DigitCount(body, before) - before ELSE 0
        size == NumberOf(SubSeq(body, before + 1, before + scale), scale)
        exponent == IF scale = 0 THEN 0 ELSE IF HasSymbol(body, end + 2, {"-"}) THEN -size ELSE size
        point == whole + exponent
        kept == Unpadded(SubSeq(digits, 1, Min(Max(point, 0), Len(digits))))
        zeros == Max(point - Len(digits), 0)
        value == NumberOf(kept, Len(kept)) * 10 ^ zeros
    IN IF kept = "" THEN 0
       ELSE IF Assert(Len(kept) + zeros <= 9 /\ Len(Unpadded(digits)) <= 15, "The model does not convert this text to an integer, because the number has too many digits.")
            THEN IF HasSymbol(number, 1, {"-"}) THEN -value ELSE value
            ELSE 0

RECURSIVE Merged(_, _)
Merged(array, other) ==
    IF other = <<>> THEN Renumbered(array)
    ELSE LET entry == Head(other) IN Merged(IF IsText(entry.key) THEN Put(array, entry.key, entry.value) ELSE Append(array, entry), Tail(other))

Assume(s, assumption) == IF s.assumed = "" THEN [s EXCEPT !.assumed = assumption] ELSE s

Forget(s, names) == [s EXCEPT !.remembered = [key \in {key \in DOMAIN @ : key[2] \notin names} |-> @[key]], !.answers = <<>>]

Agreed(Value(_), given) ==
    LET guesses == {guess \in [DOMAIN given -> BOOLEAN] : \A index \in DOMAIN given : guess[index] \in given[index]}
        first == Value(CHOOSE guess \in guesses : TRUE)
    IN IF \A guess \in guesses : ToString(Value(guess)) = ToString(first) THEN first ELSE Opaque

Decided(Value(_), given) ==
    LET guesses == {guess \in [DOMAIN given -> BOOLEAN] : \A index \in DOMAIN given : guess[index] \in given[index]}
        Decides(index) == given[index] = BOOLEAN /\ \E guess \in guesses :
            ToString(Value(guess)) /= ToString(Value([guess EXCEPT ![index] = ~@]))
        deciding == {index \in DOMAIN given : Decides(index)}
    IN IF deciding = {} THEN [value |-> Value(CHOOSE guess \in guesses : TRUE), asks |-> 0]
       ELSE [value |-> Null, asks |-> CHOOSE index \in deciding : \A other \in deciding : index <= other]

KnownTruth(value) ==
    IF value = Opaque THEN Opaque
    ELSE ToString(value) \notin {"FALSE", "0", ToString(Null), ToString(""), ToString("0"), ToString(<<>>)}

KnownNegation(answer) == IF answer = Opaque THEN Opaque ELSE ~answer

KnownName(value, names) ==
    IF Assert(value = Opaque \/ \E name \in names : Same(value, name), "The model does not know the name of this operation.")
    THEN value ELSE value

IsEntries(value) == SubSeq(ToString(value), 1, 1) = "<"

IsHandle(value) == SubSeq(ToString(value), 1, 1) = "["

RECURSIVE HoldsUnknown(_)
HoldsUnknown(value) ==
    IF IsEntries(value) THEN \E i \in 1..Len(value) : HoldsUnknown(value[i].value)
    ELSE value = Opaque \/ IsHandle(value)

KnownIdentical(value, other) ==
    IF value = Opaque \/ other = Opaque THEN Opaque
    ELSE IF IsEntries(value) /\ IsEntries(other) /\ (HoldsUnknown(value) \/ HoldsUnknown(other)) THEN Opaque
    ELSE IF IsHandle(value) /\ IsHandle(other) THEN Opaque
    ELSE Same(value, other)

IsKnownArray(array) == array = Null \/ IsEntries(array)

HasUnknownKeys(array) == array /= Null /\ array /= <<>> /\ \A i \in 1..Len(array) : Same(array[i].key, i - 1) /\ array[i].value = Opaque

KnownElement(array, key) == IF ~IsKnownArray(array) \/ ~IsKey(key) \/ HasUnknownKeys(array) THEN Opaque ELSE Get(array, key)

KnownHasItem(array, index) == IF IsEntries(array) THEN index <= Len(array) ELSE Opaque

KnownNext(array, index) == IF IsEntries(array) THEN index + 1 ELSE index

KnownItem(array, index) == IF IsEntries(array) /\ index <= Len(array) THEN array[index] ELSE Entry(Opaque, Opaque)

KnownCount(array) == IF IsEntries(array) THEN Len(array) ELSE Opaque

KnownPut(array, key, value) == IF IsKnownArray(array) /\ IsKey(key) THEN Put(IF array = Null THEN <<>> ELSE array, key, value) ELSE Opaque

HasNextKey(array) == \A i \in 1..Len(array) : IsText(array[i].key) \/ array[i].key >= 0

KnownPush(array, value) ==
    IF array = Null THEN Push(<<>>, value)
    ELSE IF IsEntries(array) /\ HasNextKey(array) THEN Push(array, value)
    ELSE Opaque

UnknownPush(array, value) == Opaque

IsCount(value) == value = Null \/ SubSeq(ToString(value), 1, 1) \in Digits

KnownLess(left, right) ==
    IF left /= Opaque /\ right /= Opaque /\ IsCount(left) /\ IsCount(right) THEN Rank(left, right) < Rank(right, left) ELSE Opaque

IsFlag(value) == ToString(value) \in {"TRUE", "FALSE"}

IsWord(value) == IsText(value) /\ SubSeq(value, 1, 1) \notin Digits \cup {"+", ".", " ", "\t", "\n", "\r", "\f"}

KnownEqual(value, constant) ==
    IF value = Opaque \/ constant = Opaque THEN Opaque
    ELSE IF IsCount(value) /\ IsCount(constant) THEN Rank(value, constant) = Rank(constant, value)
    ELSE IF IsFlag(value) \/ IsFlag(constant) THEN KnownTruth(value) = KnownTruth(constant)
    ELSE IF IsText(value) /\ constant = Null THEN value = ""
    ELSE IF IsWord(constant) /\ value = Null THEN constant = ""
    ELSE IF IsWord(constant) /\ (IsText(value) \/ IsCount(value)) THEN Same(value, constant)
    ELSE Opaque

WrittenEntry(entries, name, of) ==
    LET places == {i \in DOMAIN entries : entries[i].name = name}
        entry == entries[CHOOSE i \in places : \A other \in places : other <= i]
    IN IF places = {} \/ entry.of /= of THEN Opaque ELSE entry.value

====
