---- MODULE Php ----
EXTENDS PhpValues, Graph, Sdk

IsA(value, class, classes) == Has(value, "class") /\ value.class \in classes[class]

Size(array) == IF array = Opaque THEN Opaque ELSE Len(array)

ItemAt(array, position) == IF array = Opaque THEN Opaque ELSE array[position].value

First(array) == IF array = Opaque THEN Opaque ELSE IF array = <<>> THEN Null ELSE Head(array).value

WithoutFirst(array) == IF array \in {Opaque, <<>>} THEN array ELSE Renumbered(Tail(array))

KnownKeys(array) == IF array = Opaque THEN Opaque ELSE ArrayKeys(array)

KnownSlice(array, from, size) == IF array = Opaque THEN Opaque ELSE Renumbered(SubSeq(array, from + 1, Min(Len(array), from + size)))

Element(array, key) == IF array = Opaque \/ key = Opaque THEN Opaque ELSE Get(array, key)

WithElement(array, key, value) == IF array = Opaque \/ key = Opaque THEN Opaque ELSE Put(Container(array), key, value)

WithLast(array, value) == IF array = Opaque THEN Opaque ELSE Push(Container(array), value)

RECURSIVE Payload(_, _, _)
Payload(s, value, fields) ==
    IF Has(value, "object")
    THEN LET object == s.heap[value.object]
             names == fields[object.class]
         IN [i \in DOMAIN names |-> Entry(names[i], Payload(s, Initialized(object[names[i]]), fields))]
    ELSE IF SubSeq(ToString(value), 1, 1) = "<" THEN [i \in DOMAIN value |-> Entry(value[i].key, Payload(s, value[i].value, fields))]
    ELSE Plain(value)

====
