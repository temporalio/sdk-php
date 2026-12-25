---- MODULE Objects ----
EXTENDS LanguageValues, Graph, Sdk

RECURSIVE Payload(_, _, _)
Payload(s, value, fields) ==
    IF Has(value, "object")
    THEN LET object == s.heap[value.object]
             names == IF object.class \in DOMAIN fields THEN fields[object.class] ELSE <<>>
             Value(name) == object[OwnField(name)]
             given == SelectSeq(names, LAMBDA name : Value(name) /= Uninitialized)
         IN [i \in DOMAIN given |-> Entry(given[i], Payload(s, Value(given[i]), fields))]
    ELSE IF IsArray(value) THEN [i \in DOMAIN value |-> Entry(value[i].key, Payload(s, value[i].value, fields))]
    ELSE IF Has(value, "class") /\ Has(value, "value") THEN value.value
    ELSE IF HasObject(value) THEN Opaque
    ELSE value

IsInstance(s, value, names, classes) ==
    IF value = Opaque THEN Opaque
    ELSE LET own == ClassOf(s, value) IN own /= "" /\ \E name \in names : own = name \/ (name \in DOMAIN classes /\ own \in classes[name])

====
