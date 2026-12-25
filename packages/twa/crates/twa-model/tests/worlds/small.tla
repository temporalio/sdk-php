---- MODULE Model ----
EXTENDS PhpValues, Program

VARIABLES state, batch
RECURSIVE Recorded(_)

PhpErrors == {}

Details == {}

Described(failure, fields) == failure

ForgottenByConditions == {}

Validator(message) == [pc |-> "", up |-> 0, vars |-> <<>>]

Results(name) == {4, 9}

Errors(name, limits) == {}

Supposed(name, event) == [kind |-> "", name |-> ""]

LostErrors(name, limits) == {}

Heap == <<>>

Tuples == {}

Signals == {}

Updates == {}

MaxMessages == 0

BatchSize == 1

Cancellable == FALSE

DeferredHandlerStart == FALSE

PropagateCancellation == FALSE

LostAttempts == 0

MinimumVersions == FALSE

Cut(s) == s.cut /= {}

@CHECKS@
@SPECIFICATION@
