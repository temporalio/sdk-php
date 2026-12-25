---- MODULE Values ----
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS Null, Opaque

Throwable(class, message, previous) == [class |-> class, message |-> message, previous |-> previous]

Assuming(s, kind) == [s EXCEPT !.guessed = @ \cup {kind}]

Same(left, right) == ToString(left) = ToString(right)

====
