---- MODULE Choices ----
EXTENDS Values

Guessing(s) == [tape |-> <<>>, asked |-> FALSE, guessed |-> FALSE, choices |-> <<>>, answers |-> <<>>, remembered |-> <<>>, reads |-> 0, cut |-> {}] @@ s

IsAsked(s) == "asked" \in DOMAIN s /\ (s.asked \/ s.cut /= {})

Guess(s, place) ==
    IF s.tape = <<>> THEN [state |-> [s EXCEPT !.asked = TRUE], answer |-> FALSE]
    ELSE [state |-> [s EXCEPT !.tape = Tail(@), !.guessed = TRUE, !.choices = Append(@, [event |-> "choice", answer |-> Head(s.tape)] @@ place)],
          answer |-> Head(s.tape)]

GuessesOf(s, run) ==
    IF "tape" \notin DOMAIN s THEN s
    ELSE [s EXCEPT !.tape = run.tape, !.asked = run.asked, !.guessed = run.guessed, !.choices = run.choices, !.remembered = run.remembered, !.reads = run.reads, !.cut = run.cut]

Remember(s, key, answer) == [s EXCEPT !.remembered = (key :> answer) @@ @]

MaxReads == 200

ReadAgain(s, keys) ==
    IF ~\E key \in keys : key[3] /\ key \in DOMAIN s.remembered THEN s
    ELSE IF Assert(s.reads < MaxReads, "One workflow task reads data that does not change in a task more than " \o ToString(MaxReads) \o " times. Make sure that each loop of the task has an end.")
         THEN [s EXCEPT !.reads = @ + 1]
         ELSE s

EndOfTask(s) == [s EXCEPT !.answers = <<>>, !.reads = 0, !.remembered = [key \in {key \in DOMAIN @ : ~key[3]} |-> @[key]]]

====
