---- MODULE Values ----
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS Null, Opaque

Throwable(class, message, previous) == [class |-> class, message |-> message, previous |-> previous]

Same(left, right) == ToString(left) = ToString(right)

====
