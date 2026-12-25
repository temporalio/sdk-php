VARIABLES merged, names, position

ReplayInit ==
    /\ state = PlainStart
    /\ batch = <<>>
    /\ merged = Runtime!Timed(PlainStart)
    /\ names = <<>>
    /\ position = 1

Replaying(events) ==
    LET real == Runtime!RealEvents(names, events, state.messages)
        after == Runtime!Answered(merged, events)
    IN /\ state' = Runtime!Unchosen(Runtime!Recounted(Runtime!Answered(state, real)))
       /\ batch' = real
       /\ merged' = Runtime!Clean(merged, after)
       /\ names' = Runtime!NextNames(names, merged, after, state.nextId)
       /\ position' = position + 1

ReplayNext == position <= Len(Moves) /\ Replaying(Moves[position])

Replay == ReplayInit /\ [][ReplayNext]_<<state, batch, merged, names, position>>

Unreplayed == position <= Len(Moves)
