---- MODULE Outcome ----
EXTENDS Model

OpenAtTheEnd ==
    {<<state.operations[id].kind, state.operations[id].name>> :
         id \in {id \in DOMAIN state.operations : state.operations[id].status = "open" /\ state.operations[id].kind /= "timer"}}

PrintedOutcome == Runtime!Closed(state) => PrintT(<<"outcome", state.status, state.result, state.phpError, OpenAtTheEnd>>)

====
