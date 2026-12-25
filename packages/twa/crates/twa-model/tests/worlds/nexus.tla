---- MODULE Model ----
EXTENDS Php

VARIABLES state, batch
RECURSIVE Recorded(_)

Subclasses == ("Temporal\\Exception\\Failure\\CanceledFailure" :> {"CanceledFailure"}) @@ ("Temporal\\Exception\\Failure\\NexusOperationFailure" :> {"NexusOperationFailure"})

PhpErrors == {}

Details == {}

Described(failure, fields) == LET asked == DOMAIN fields \cap Details IN IF asked = {} THEN failure ELSE [name \in asked |-> fields[name]] @@ failure

ForgottenByConditions == {}

@PROGRAM@Validator(message) ==
    [pc |-> "", up |-> 0, vars |-> <<>>]

Results(name) ==
    CASE name = "hello" -> {<<Entry("message", "message")>>}
      [] OTHER -> {}

Errors(name, limits) ==
    CASE name = "hello" -> {Throwable("HandlerException", Opaque, Null)@ERRORS@}
      [] OTHER -> {}

Supposed(name, event) == [kind |-> "", name |-> ""]

LostErrors(name, limits) ==
    {}

Heap == <<<<>>>>

Tuples == {}

Signals == {}

Updates == {}

MaxMessages == 1

BatchSize == 1

Cancellable == FALSE

DeferredHandlerStart == FALSE

PropagateCancellation == FALSE

LostAttempts == 0

MinimumVersions == FALSE

Cut(s) == s.cut /= {} \/ (s.status \in {"new", "running"} /\ Cardinality({id \in DOMAIN s.operations : s.operations[id].kind \notin {"childStart", "nexusStart"}}) > 8)

StandardStarts1 == ~(\E id \in DOMAIN state.operations : state.operations[id].name = "hello")

@SPECIFICATION@