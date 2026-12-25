---- MODULE Facts ----
EXTENDS WorkflowRuntime

OperationsWith(s, Is(_)) == {id \in DOMAIN s.operations : Is(s.operations[id])}

OpenAtTheEnd(s) == IF Closed(s) THEN OperationsWith(s, LAMBDA operation : operation.status = "open" /\ operation.kind /= "timer" /\ "gone" \notin DOMAIN operation) ELSE {}

StartsOfThisTask(s, names) == {id \in OperationsWith(s, LAMBDA operation : operation.name \in names) : IsNew(s, id)}

HandlersAtTheEnd(s) == IF Closed(s) THEN RunningHandlers(s) ELSE {}

====
