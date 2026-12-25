---- MODULE Model ----
EXTENDS Php

VARIABLES state, batch
RECURSIVE Recorded(_)

Subclasses == ("Throwable" :> {"Error", "ApplicationFailure", "ActivityFailure", "CanceledFailure", "ChildWorkflowFailure", "NexusOperationFailure", "ServerFailure", "TerminatedFailure", "TimeoutFailure", "Reasons", "HandlerException"})

PhpErrors == {"Error"}

Details == {}

Described(failure, fields) == LET asked == DOMAIN fields \cap Details IN IF asked = {} THEN failure ELSE [name \in asked |-> fields[name]] @@ failure

ForgottenByConditions == {}

@PROGRAM@Validator(message) ==
    [pc |-> "", up |-> 0, vars |-> <<>>]

Results(name) ==
    CASE name = "find_bad_nodes" -> {Opaque}
      [] name = "assign_nodes_to_job" -> {Opaque}
      [] name = "unassign_nodes_for_job" -> {Opaque}
      [] OTHER -> {}

Errors(name, limits) ==
    CASE name = "find_bad_nodes" -> {Throwable("ApplicationFailure", Opaque, Null)}
      [] name = "assign_nodes_to_job" -> {Throwable("ApplicationFailure", Opaque, Null)}
      [] name = "unassign_nodes_for_job" -> {Throwable("ApplicationFailure", Opaque, Null)}
      [] OTHER -> {}

Supposed(name, event) == [kind |-> "", name |-> ""]

LostErrors(name, limits) ==
    {}

Heap == <<[class |-> "MessageHandlerWorkflow", state |-> Uninitialized, nodesLock |-> Uninitialized, maxHistoryLength |-> Uninitialized, sleepIntervalSeconds |-> Uninitialized]>>

Tuples == {}

Signals == {[event |-> "signal", message |-> ("start_cluster" :> <<>>)], [event |-> "signal", message |-> ("shutdown_cluster" :> <<>>)]}

Updates == {[event |-> "update", message |-> ("assign_nodes_to_job" :> <<<<Entry("totalNumNodes", 1), Entry("jobName", "jobName")>>>>)], [event |-> "update", message |-> ("delete_job" :> <<<<Entry("jobName", "jobName")>>>>)]}

MaxMessages == 1

BatchSize == 1

Cancellable == FALSE

DeferredHandlerStart == FALSE

PropagateCancellation == FALSE

LostAttempts == 0

MinimumVersions == FALSE

Cut(s) == s.cut /= {} \/ (s.status \in {"new", "running"} /\ Cardinality({id \in DOMAIN s.operations : s.operations[id].kind \notin {"childStart", "nexusStart"}}) > @BOUND@)

StandardStarts1 == ~(\E id \in DOMAIN state.operations : state.operations[id].name = "find_bad_nodes")

StandardStarts2 == ~(\E id \in DOMAIN state.operations : state.operations[id].name = "assign_nodes_to_job")

StandardStarts3 == ~(\E id \in DOMAIN state.operations : state.operations[id].name = "unassign_nodes_for_job")

@SPECIFICATION@