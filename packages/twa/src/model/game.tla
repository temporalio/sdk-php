VARIABLE Game_Others

RECURSIVE Game_Distinct(_, _)
Game_Distinct(states, found) ==
    IF states = <<>> THEN found
    ELSE Game_Distinct(Tail(states), IF \E i \in DOMAIN found : found[i] = Head(states) THEN found ELSE Append(found, Head(states)))

Game_Owe(states) == LET open == Game_Distinct(states \o Game_Others, <<>>) IN state' = Head(open) /\ Game_Others' = Tail(open)

Game_Deliver(events) ==
    LET runs == Runtime!Runs(state, events) IN
    /\ \A index \in DOMAIN runs : \A i \in DOMAIN runs[index].choices : "reason" \notin DOMAIN runs[index].choices[i]
    /\ Game_Owe([index \in DOMAIN runs |-> [Game_Run EXCEPT !.guessed = FALSE]])
    /\ batch' = events

Game_Lose(id) ==
    LET answers == SelectSeq(<<TRUE, FALSE>>, LAMBDA permits : permits \in Runtime!Permissions(state, id)) IN
    /\ Game_Owe([i \in DOMAIN answers |-> [Runtime!Lose(state, id, answers[i]) EXCEPT !.guessed = FALSE]])
    /\ batch' = <<>>

Game_Next ==
    \/ Game_Broken /\ Game_Others /= <<>> /\ Game_Owe(<<>>) /\ batch' = <<>>
    \/ ~Game_Broken /\ \E events \in Runtime!Batches(state) : Game_Deliver(events)
    \/ ~Game_Broken /\ \E id \in Runtime!Losable(state) : Game_Lose(id)
    \/ UNCHANGED <<state, batch, Game_Others>>

Game_Spec == (Init /\ Game_Others = <<>>) /\ [][Game_Next]_<<state, batch, Game_Others>>

Game_State == <<state, Game_Others>>

Game_IsOpen == ~(Game_Broken /\ Game_Others = <<>>)
