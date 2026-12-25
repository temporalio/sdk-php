---- MODULE Choices ----
EXTENDS Values

Guessing(s) == [tape |-> <<>>, taken |-> <<>>, guessed |-> {}, choices |-> <<>>, answers |-> <<>>, remembered |-> <<>>, cut |-> {}] @@ s

IsCut(s) == "cut" \in DOMAIN s /\ s.cut /= {}

MaxAnswers == 40

TooManyQuestions == {"a task with too many conditions on data that is not known"}

Guess(s, place) ==
    IF Len(s.taken) >= MaxAnswers THEN [state |-> [s EXCEPT !.cut = TooManyQuestions], answer |-> FALSE]
    ELSE LET position == Len(s.taken) + 1
             answer == position > Len(s.tape) \/ s.tape[position]
         IN [state |-> [Assuming(s, "data") EXCEPT !.taken = Append(@, answer), !.choices = Append(@, [event |-> "choice", answer |-> answer] @@ place)],
             answer |-> answer]

GuessesOf(s, run) ==
    IF "tape" \notin DOMAIN s THEN s
    ELSE [s EXCEPT !.taken = run.taken, !.guessed = run.guessed, !.choices = run.choices, !.remembered = run.remembered, !.cut = run.cut]

Remember(s, key, answer) == [s EXCEPT !.remembered = (key :> answer) @@ @]

====
