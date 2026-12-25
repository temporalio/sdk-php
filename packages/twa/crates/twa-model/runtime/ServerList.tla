---- MODULE ServerList ----
EXTENDS Server

Neighbours(s, id) ==
    IF id \notin DOMAIN s.operations THEN {}
    ELSE CASE s.operations[id].kind \in {"nexus", "child"} -> {id + 1}
           [] s.operations[id].kind \in {"nexusStart", "childStart"} -> {id - 1}
           [] OTHER -> {}

TimerOrder == {"seconds", "milliseconds", "overtakes"}

SettledOperation(s, id, operation) ==
    CASE operation.kind = "childStart" -> operation
      [] "overtakes" \in DOMAIN operation ->
           IF id \in s.live THEN [operation EXCEPT !.overtakes = @ \cap s.live]
           ELSE [field \in DOMAIN operation \ TimerOrder |-> operation[field]]
      [] OTHER -> [operation EXCEPT !.args = <<>>]

ServerSettled(s) ==
    LET ended == Closed(s) IN
    [s EXCEPT !.operations = [id \in DOMAIN @ |-> SettledOperation(s, id, @[id])], !.commands = <<>>,
              !.live = IF ended THEN {} ELSE @, !.messages = IF ended THEN 0 ELSE @]

====
