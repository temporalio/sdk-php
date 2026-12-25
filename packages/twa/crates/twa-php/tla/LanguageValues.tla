---- MODULE LanguageValues ----
EXTENDS PhpValues

RECURSIVE HasOpaque(_)
HasOpaque(value) ==
    LET first == SubSeq(ToString(value), 1, 1) IN
    IF value = Opaque THEN TRUE
    ELSE IF first \in {"<", "["} THEN \E part \in DOMAIN value : HasOpaque(value[part])
    ELSE FALSE

IsArray(value) == SubSeq(ToString(value), 1, 1) = "<"

IsKnownNumber(value) == value /= Opaque /\ IsCount(value)

Kind(value) ==
    LET first == SubSeq(ToString(value), 1, 1) IN
    IF first = "\"" THEN "string"
    ELSE IF first = "<" THEN "array"
    ELSE IF first = "[" THEN "object"
    ELSE IF first \in Digits THEN "int"
    ELSE IF value = Null THEN "null"
    ELSE IF IsFlag(value) THEN "bool"
    ELSE "unknown"

KnownKind(value, kinds) == IF Kind(value) = "unknown" THEN Opaque ELSE Kind(value) \in kinds

RECURSIVE KnownSame(_, _)
KnownSame(left, right) ==
    IF left = Opaque \/ right = Opaque THEN Opaque
    ELSE IF Kind(left) /= Kind(right) THEN FALSE
    ELSE IF Kind(left) \notin {"array", "object"} THEN Same(left, right)
    ELSE IF DOMAIN left /= DOMAIN right THEN FALSE
    ELSE IF \E part \in DOMAIN left : KnownSame(left[part], right[part]) = FALSE THEN FALSE
    ELSE IF HasOpaque(left) \/ HasOpaque(right) THEN Opaque
    ELSE TRUE

KnownSum(left, right) ==
    IF ~IsKnownNumber(left) \/ ~IsKnownNumber(right) THEN Opaque
    ELSE LET first == Number(left)
             second == Number(right)
         IN IF (IF second > 0 THEN first <= Largest - second ELSE first >= -Largest - second) THEN first + second ELSE Opaque

KnownNegative(value) == IF IsKnownNumber(value) THEN -Number(value) ELSE Opaque

KnownDifference(left, right) == KnownSum(left, KnownNegative(right))

KnownDecrement(value) == IF value = Null THEN Null ELSE KnownDifference(value, 1)

KnownProduct(left, right) ==
    IF ~IsKnownNumber(left) \/ ~IsKnownNumber(right) THEN Opaque
    ELSE LET first == Number(left)
             second == Number(right)
         IN IF first = 0 \/ Magnitude(second) <= Largest \div Magnitude(first) THEN first * second ELSE Opaque

KnownRemainder(left, right) ==
    IF ~IsKnownNumber(left) \/ ~IsKnownNumber(right) \/ right \in {0, Null} THEN Opaque ELSE Remainder(Number(left), right)

KnownQuotient(left, right) ==
    IF KnownRemainder(left, right) /= 0 THEN Opaque
    ELSE LET size == Magnitude(Number(left)) \div Magnitude(right)
         IN IF (Number(left) < 0) = (right < 0) THEN size ELSE -size

KnownText(value) ==
    IF value = Opaque THEN Opaque
    ELSE IF IsText(value) THEN value
    ELSE IF ToString(value) = "TRUE" THEN "1"
    ELSE IF ToString(value) = "FALSE" \/ value = Null THEN ""
    ELSE IF IsCount(value) THEN ToString(value)
    ELSE Opaque

KnownJoined(left, right) ==
    LET first == KnownText(left)
        second == KnownText(right)
    IN IF first = Opaque \/ second = Opaque THEN Opaque ELSE first \o second

KnownLessOrEqual(left, right) == KnownNegation(KnownLess(right, left))

KnownDifferent(left, right) ==
    LET first == KnownTruth(left)
        second == KnownTruth(right)
    IN IF first = Opaque \/ second = Opaque THEN Opaque ELSE first /= second

KnownCount(value) == IF value /= Opaque /\ IsArray(value) THEN Len(value) ELSE Opaque

KnownItems(value) == IF Kind(value) = "array" THEN value ELSE Opaque

KnownItem(array, position) == IF array = Opaque \/ position = Opaque THEN Opaque ELSE array[position].value

KnownKey(array, position) == IF array = Opaque \/ position = Opaque THEN Opaque ELSE array[position].key

KnownFirst(array) == IF KnownCount(array) = Opaque THEN Opaque ELSE IF array = <<>> THEN Null ELSE Head(array).value

WithoutFirst(array) == IF KnownCount(array) = Opaque THEN Opaque ELSE IF array = <<>> THEN array ELSE Renumbered(Tail(array))

KnownKeys(arguments) == IF Len(arguments) /= 1 \/ KnownCount(arguments[1]) = Opaque THEN Opaque ELSE ArrayKeys(arguments[1])

KnownValues(array) == IF KnownCount(array) = Opaque THEN Opaque ELSE ArrayValues(array)

IsPlainKey(key) == key /= Opaque /\ IsKey(key)

KnownElement(array, key) ==
    IF array = Null THEN Null ELSE IF KnownCount(array) = Opaque \/ ~IsPlainKey(key) THEN Opaque ELSE Get(array, key)

WithElement(array, key, value) ==
    IF array = Null /\ IsPlainKey(key) THEN <<Entry(key, value)>>
    ELSE IF KnownCount(array) = Opaque \/ ~IsPlainKey(key) THEN Opaque
    ELSE Put(array, key, value)

RECURSIVE Pairs(_)
Pairs(items) ==
    IF items = <<>> THEN <<>>
    ELSE WithElement(Pairs(SubSeq(items, 1, Len(items) - 2)), items[Len(items) - 1], items[Len(items)])

HasKnownNextKey(array) == \A position \in DOMAIN array : IsText(array[position].key) \/ array[position].key >= 0

WithLast(array, value) ==
    IF array = Null THEN <<Entry(0, value)>>
    ELSE IF KnownCount(array) = Opaque \/ ~HasKnownNextKey(array) THEN Opaque
    ELSE Push(array, value)

IsLargest(array, key) == ~IsText(key) /\ HasKey(array, key) /\ \A position \in DOMAIN array : IsText(array[position].key) \/ array[position].key <= key

WithoutElement(array, key) ==
    IF array = Null THEN Null
    ELSE IF KnownCount(array) = Opaque \/ ~IsPlainKey(key) THEN Opaque
    ELSE IF IsLargest(array, key) THEN Opaque
    ELSE Without(array, key)

KnownSize(arguments) == IF Len(arguments) = 1 THEN KnownCount(arguments[1]) ELSE Opaque

IsWhole(value) == Kind(value) = "int"

AreItems(array, IsItem(_)) == Kind(array) = "array" /\ \A position \in DOMAIN array : IsItem(array[position].value)

IsPrinted(value) == KnownText(value) /= Opaque

IsAscii(value) == IsText(value) /\ \A position \in 1..Len(value) : SubSeq(value, position, position) \in Ascii

KnownInteger(value) ==
    IF IsKnownNumber(value) THEN Number(value)
    ELSE IF IsWord(value) THEN 0
    ELSE IF IsFlag(value) \/ Kind(value) = "array" THEN IF KnownTruth(value) THEN 1 ELSE 0
    ELSE Opaque

KnownRange(arguments) ==
    IF Len(arguments) = 2 /\ IsWhole(arguments[1]) /\ IsWhole(arguments[2]) THEN RangeArray(arguments[1], arguments[2]) ELSE Opaque

KnownFilled(keys, value) == IF AreItems(keys, IsPlainKey) THEN FillKeys(keys, value) ELSE Opaque

KnownIn(arguments) ==
    LET value == arguments[1]
        array == arguments[2]
        isStrict == Len(arguments) = 3
        Answer(item) == IF isStrict THEN KnownSame(item, value) ELSE KnownEqual(item, value)
    IN IF Kind(array) /= "array" \/ (isStrict /\ ~Same(arguments[3], TRUE)) THEN Opaque
       ELSE IF \E position \in DOMAIN array : Answer(array[position].value) = TRUE THEN TRUE
       ELSE IF \E position \in DOMAIN array : Answer(array[position].value) = Opaque THEN Opaque
       ELSE FALSE

IsPart(arguments) == Len(arguments) \in {2, 3} /\ \A position \in 2..Len(arguments) : IsWhole(arguments[position]) \/ (position = 3 /\ arguments[3] = Null)

PartLength(arguments) == IF Len(arguments) = 2 \/ arguments[Len(arguments)] = Null THEN Len(arguments[1]) ELSE arguments[3]

KnownSlice(arguments) ==
    IF Kind(arguments[1]) = "array" /\ IsPart(arguments) THEN Slice(arguments[1], arguments[2], PartLength(arguments)) ELSE Opaque

KnownPart(arguments) ==
    IF ~IsAscii(arguments[1]) \/ ~IsPart(arguments) THEN Opaque
    ELSE LET size == Len(arguments[1])
             start == IF arguments[2] < 0 THEN Max(0, size + arguments[2]) ELSE arguments[2]
             length == PartLength(arguments)
             end == IF length < 0 THEN size + length ELSE Min(size, start + length)
         IN IF start >= end THEN "" ELSE SubSeq(arguments[1], start + 1, end)

KnownHasKey(key, array) == IF Kind(array) = "array" /\ IsPlainKey(key) THEN HasKey(array, key) ELSE Opaque

KnownUnique(arguments) == IF Len(arguments) = 1 /\ AreItems(arguments[1], IsPrinted) THEN Unique(arguments[1]) ELSE Opaque

KnownImplode(arguments) ==
    IF Len(arguments) = 2 /\ IsText(arguments[1]) /\ AreItems(arguments[2], IsPrinted) THEN Implode(arguments[1], Values(arguments[2])) ELSE Opaque

KnownSorted(arguments) ==
    IF Len(arguments) = 1 /\ AreItems(arguments[1], IsWhole) THEN List(SortSeq(Values(arguments[1]), LAMBDA left, right : left < right))
    ELSE IF Len(arguments) = 1 /\ AreItems(arguments[1], IsPlainText) THEN List(SortSeq(Values(arguments[1]), TextPrecedes))
    ELSE Opaque

RECURSIVE Formatted(_, _)
Formatted(format, values) ==
    LET After(count) == SubSeq(format, count + 1, Len(format)) IN
    IF Len(format) = 0 THEN ""
    ELSE IF ~StartsWith(format, "%") THEN KnownJoined(SubSeq(format, 1, 1), Formatted(After(1), values))
    ELSE IF StartsWith(format, "%%") THEN KnownJoined("%", Formatted(After(2), values))
    ELSE IF values = <<>> THEN Opaque
    ELSE IF StartsWith(format, "%s") THEN KnownJoined(Head(values), Formatted(After(2), Tail(values)))
    ELSE IF StartsWith(format, "%d") THEN KnownJoined(KnownInteger(Head(values)), Formatted(After(2), Tail(values)))
    ELSE Opaque

KnownFormat(arguments) == IF IsText(arguments[1]) THEN Formatted(arguments[1], Tail(arguments)) ELSE Opaque

Raised(class, message) == Throwable(class, message, Null)

ErrorOfUnknown(result) == IF result = Opaque THEN Opaque ELSE Null

ShownKind(value) == IF Kind(value) \in {"string", "array", "int", "null"} THEN Kind(value) ELSE Opaque

ArgumentError(value, kinds, rule) ==
    IF Kind(value) \in {"unknown", "object"} THEN Opaque
    ELSE IF Kind(value) \in kinds THEN Null
    ELSE Raised("TypeError", KnownJoined(rule, KnownJoined(ShownKind(value), " given")))

CountError(arguments) ==
    IF Len(arguments) = 1 THEN ArgumentError(arguments[1], {"array"}, "count(): Argument #1 ($value) must be of type Countable|array, ") ELSE Opaque

KeyError(key) ==
    IF Kind(key) \in {"unknown", "object"} THEN Opaque
    ELSE IF Kind(key) = "array" THEN Raised("TypeError", Opaque)
    ELSE Null

RECURSIVE PairsError(_)
PairsError(items) == IF items = <<>> THEN Null ELSE IF KeyError(items[1]) /= Null THEN KeyError(items[1]) ELSE PairsError(SubSeq(items, 3, Len(items)))

NextKeyError(array) == ErrorOfUnknown(WithLast(array, Null))

ArithmeticError(left, right, sign) ==
    LET kinds == {Kind(left), Kind(right)}
        IsNumber(value) == IsKnownNumber(value) \/ IsFlag(value)
    IN IF kinds \cap {"unknown", "object"} /= {} THEN Opaque
       ELSE IF IsNumber(left) /\ IsNumber(right) THEN Null
       ELSE IF sign = "+" /\ kinds = {"array"} THEN Null
       ELSE IF "array" \notin kinds /\ ~IsWord(left) /\ ~IsWord(right) THEN Opaque
       ELSE Raised("TypeError", KnownJoined("Unsupported operand types: ", KnownJoined(ShownKind(left), KnownJoined(" " \o sign \o " ", ShownKind(right)))))

DivisionError(left, right, sign, message) ==
    LET error == ArithmeticError(left, right, sign)
        isZero == (IsKnownNumber(right) \/ IsFlag(right)) /\ KnownTruth(right) = FALSE
    IN IF error = Null /\ KnownTruth(right) = FALSE THEN Raised("DivisionByZeroError", message)
       ELSE IF Kind(left) = "unknown" /\ isZero THEN Raised("DivisionByZeroError", Opaque)
       ELSE error

TextError(value) == IF Kind(value) \in {"unknown", "object"} THEN Opaque ELSE Null

JoinedError(left, right) == IF TextError(left) = Opaque THEN Opaque ELSE TextError(right)

ComparedError(left, right) == IF HasOpaque(left) \/ HasOpaque(right) \/ HasObject(left) \/ HasObject(right) THEN Opaque ELSE Null

NoObjectMessage(value, method) ==
    LET shown == IF IsFlag(value) THEN (IF KnownTruth(value) THEN "true" ELSE "false") ELSE ShownKind(value) IN
    KnownJoined("Call to a member function " \o method \o "() on ", shown)

KnownUnmatched(value) ==
    IF Kind(value) \in {"unknown", "object"} \/ (IsText(value) /\ \E position \in 1..Len(value) : SubSeq(value, position, position) \notin Printable) THEN Opaque
    ELSE Unhandled(value)

====
