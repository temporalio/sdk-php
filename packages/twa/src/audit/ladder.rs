use super::{FIRST_BOUND, LAST_BOUND, limited, name_growing, needs_operations};
use crate::error::Result;
use crate::model::merged::Merged;
use crate::open::Open;
use crate::{Outcome, Verdict};

pub(super) struct Rung {
    pub world: usize,
    pub bound: usize,
    pub checks: Option<Vec<String>>,
}

pub(super) struct Claim {
    pub world: usize,
    pub bound: Option<usize>,
    pub outcome: Outcome,
    strength: Strength,
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Strength {
    Limit,
    Error,
    Bound,
    Guessed,
    Final,
}

impl Strength {
    fn of(outcome: &Outcome, is_stopped: bool) -> Self {
        match outcome.verdict {
            Verdict::Error if is_stopped => Self::Limit,
            Verdict::Error => Self::Error,
            _ if limited(outcome) => Self::Limit,
            _ if needs_operations(outcome) => Self::Bound,
            _ => Self::Final,
        }
    }
}

pub(super) trait Search {
    fn check(&mut self, rung: &Rung) -> Result<Vec<Outcome>>;
    fn check_without_a_bound(&mut self, world: usize, checks: Vec<String>) -> Result<Merged>;
    fn enters_after(&mut self, world: usize) -> Result<Option<usize>>;
    fn goes_deeper(&self, world: usize) -> bool;
}

impl Claim {
    fn gives_way_to(&self, new: &Self) -> bool {
        match self.strength {
            Strength::Limit => true,
            Strength::Bound if self.world == new.world => new.strength >= Strength::Bound,
            strength => new.strength > strength,
        }
    }
}

pub(super) struct Climbed {
    pub claims: Vec<Claim>,
    pub world: usize,
    pub bound: Option<usize>,
    pub never_finishes: bool,
}

pub(super) fn climb(first: usize, last_bound: usize, search: &mut impl Search) -> Result<Climbed> {
    let mut claims = vec![];
    let mut complete = None;
    let mut merged = None;
    let mut rung = Rung { world: first, bound: FIRST_BOUND, checks: None };
    loop {
        let outcomes = search.check(&rung)?;
        let mut is_stopped = outcomes.iter().any(limited);
        let proves = !is_stopped || outcomes.iter().any(|outcome| Strength::of(outcome, is_stopped) == Strength::Final);
        if (complete.is_none() && !is_stopped) || (complete.is_some_and(|(world, _)| world == rung.world) && proves) {
            complete = Some((rung.world, rung.bound));
        }
        merge(&mut claims, outcomes, &rung, is_stopped);
        if merged.is_none() && last_bound > FIRST_BOUND {
            let found = without_a_bound(&mut claims, rung.world, search)?;
            is_stopped &= claims.iter().any(|claim| claim.strength == Strength::Limit);
            merged = Some(found);
        }
        let open: Vec<String> = claims.iter().filter(|claim| claim.strength < Strength::Final).map(|claim| claim.outcome.check.clone()).collect();
        let is_cut = claims.iter().any(|claim| [Strength::Bound, Strength::Guessed].contains(&claim.strength));
        let goes_deeper = !is_stopped && is_cut && rung.bound < last_bound && search.goes_deeper(rung.world);
        let next = match (open.is_empty(), goes_deeper) {
            (true, _) => None,
            (false, true) => Some(rung.world),
            _ if !is_stopped && rung.bound >= LAST_BOUND => None,
            _ => search.enters_after(rung.world)?,
        };
        let Some(world) = next else {
            let (world, bound) = complete.unwrap_or((rung.world, rung.bound));
            let is_closed = claims.iter().all(|claim| claim.outcome.open.is_none());
            let bound = if is_closed && claims.iter().any(|claim| claim.bound.is_none()) { None } else { Some(bound) };
            let Merged { never_finishes, growing, .. } = merged.unwrap_or_default();
            if !growing.is_empty() {
                claims.iter_mut().filter(|claim| claim.strength == Strength::Bound).for_each(|claim| name_growing(&mut claim.outcome, &growing));
            }
            return Ok(Climbed { claims, world, bound, never_finishes });
        };
        rung = Rung { world, bound: if is_stopped { rung.bound } else { last_bound.min(rung.bound * 2) }, checks: Some(open) };
    }
}

fn without_a_bound(claims: &mut [Claim], world: usize, search: &mut impl Search) -> Result<Merged> {
    let is_open = |claim: &&Claim| claim.outcome.open.is_some_and(|open| open != Open::NoProgress);
    let open: Vec<String> = claims.iter().filter(is_open).map(|claim| claim.outcome.check.clone()).collect();
    if open.is_empty() {
        return Ok(Merged::default());
    }
    let mut merged = search.check_without_a_bound(world, open)?;
    for outcome in std::mem::take(&mut merged.outcomes) {
        if let Some(claim) = claims.iter_mut().find(|claim| claim.outcome.check == outcome.check)
            && Strength::of(&outcome, false) == Strength::Final
        {
            let strength = if outcome.verdict == Verdict::Possible && claim.strength < Strength::Final { Strength::Guessed } else { Strength::Final };
            *claim = Claim { world, bound: None, outcome, strength };
        }
    }

    Ok(merged)
}

fn merge(claims: &mut Vec<Claim>, outcomes: Vec<Outcome>, rung: &Rung, is_stopped: bool) {
    for outcome in outcomes {
        let claim = claims.iter().position(|claim| claim.outcome.check == outcome.check);
        let new = Claim { world: rung.world, bound: Some(rung.bound), strength: Strength::of(&outcome, is_stopped), outcome };
        match claim {
            Some(index) if claims[index].gives_way_to(&new) => claims[index] = new,
            Some(_) => {}
            None => claims.push(new),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open::Open;
    use crate::rules::unviolated;
    use Verdict::{Error, Holds, Possible, Violated};

    #[derive(Clone, Copy)]
    enum Answer {
        Is(Verdict),
        Cut,
        Limit,
        Stall,
    }
    use Answer::{Cut, Is, Limit, Stall};

    type Round = (usize, usize, Vec<(&'static str, Answer)>);

    struct Rounds {
        rounds: Vec<Round>,
        without_a_bound: Vec<(&'static str, Answer)>,
        worlds: usize,
        time: usize,
        asked: Vec<String>,
    }

    fn outcome(check: &str, answer: Answer, bound: usize) -> Outcome {
        let (verdict, message, open) = match answer {
            Is(verdict) => (verdict, None, None),
            Cut => (Verdict::Undetermined, Some(unviolated(check, bound, "")), Some(Open::Operations)),
            Limit => (Verdict::Undetermined, Some("limit".into()), Some(Open::Limit)),
            Stall => (Verdict::Undetermined, Some("stall".into()), Some(Open::NoProgress)),
        };

        Outcome {
            rule: check.into(),
            check: check.into(),
            passed: verdict == Holds,
            verdict,
            message,
            values: vec![],
            unreached: None,
            trace: vec![],
            r#loop: None,
            library_calls: vec![],
            assumptions: vec![],
            open,
        }
    }

    impl Search for Rounds {
        fn check(&mut self, rung: &Rung) -> Result<Vec<Outcome>> {
            let (_, _, answers) = self.rounds.iter().find(|(world, bound, _)| (*world, *bound) == (rung.world, rung.bound)).unwrap();
            let is_asked = |check: &str| rung.checks.as_ref().is_none_or(|checks| checks.iter().any(|other| other == check));
            let outcomes: Vec<_> = answers.iter().filter(|(check, _)| is_asked(check)).map(|(check, answer)| outcome(check, *answer, rung.bound)).collect();
            self.asked.push(format!("{}/{} {}", rung.world, rung.bound, outcomes.iter().map(|outcome| outcome.check.as_str()).collect::<String>()));

            Ok(outcomes)
        }

        fn check_without_a_bound(&mut self, _: usize, checks: Vec<String>) -> Result<Merged> {
            let asked = self.without_a_bound.iter().filter(|(check, _)| checks.iter().any(|other| other == check));

            Ok(Merged { outcomes: asked.map(|(check, answer)| outcome(check, *answer, LAST_BOUND)).collect(), ..Merged::default() })
        }

        fn enters_after(&mut self, world: usize) -> Result<Option<usize>> {
            Ok(Some(world + 1).filter(|next| *next < self.worlds))
        }

        fn goes_deeper(&self, _: usize) -> bool {
            self.asked.len() < self.time
        }
    }

    fn climbed(rounds: Vec<Round>, worlds: usize, time: usize) -> (Vec<String>, Vec<String>) {
        climbed_with(vec![], rounds, worlds, time)
    }

    fn climbed_with(without_a_bound: Vec<(&'static str, Answer)>, rounds: Vec<Round>, worlds: usize, time: usize) -> (Vec<String>, Vec<String>) {
        let mut search = Rounds { rounds, without_a_bound, worlds, time, asked: vec![] };
        let claims = climb(0, LAST_BOUND, &mut search).unwrap().claims;
        let shown = |claim: &Claim| {
            let verdict =
                if claim.outcome.verdict == Verdict::Undetermined { claim.outcome.message.clone().unwrap() } else { crate::report::verdict(&claim.outcome) };
            let bound = claim.bound.map_or("-".into(), |bound| bound.to_string());
            format!("{} {}/{bound} {verdict}", claim.outcome.check, claim.world)
        };

        (search.asked, claims.iter().map(shown).collect())
    }

    #[test]
    fn limit_of_a_deeper_round_gives_the_open_checks_to_the_next_world() {
        let rounds = vec![(0, 8, vec![("A", Is(Holds)), ("B", Cut)]), (0, 16, vec![("B", Limit)]), (1, 16, vec![("B", Is(Holds))])];

        let (asked, claims) = climbed(rounds, 2, 9);

        assert_eq!(asked, ["0/8 AB", "0/16 B", "1/16 B"]);
        assert_eq!(claims, ["A 0/8 holds", "B 1/16 holds"]);
    }

    #[test]
    fn limit_of_the_first_round_starts_the_next_world_at_the_same_bound() {
        let rounds = vec![(0, 8, vec![("A", Limit), ("B", Limit)]), (1, 8, vec![("A", Is(Holds)), ("B", Cut)]), (1, 16, vec![("B", Is(Holds))])];

        let (asked, claims) = climbed(rounds, 2, 9);

        assert_eq!(asked, ["0/8 AB", "1/8 AB", "1/16 B"]);
        assert_eq!(claims, ["A 1/8 holds", "B 1/16 holds"]);
    }

    #[test]
    fn violation_of_a_stronger_world_stays() {
        let rounds = vec![(0, 8, vec![("A", Is(Violated)), ("B", Limit)]), (1, 8, vec![("A", Is(Holds)), ("B", Is(Holds))])];

        assert_eq!(climbed(rounds, 2, 9).1, ["A 0/8 violated", "B 1/8 holds"]);
    }

    #[test]
    fn end_of_the_time_gives_the_open_checks_to_the_next_world() {
        let rounds = vec![(0, 8, vec![("A", Cut)]), (1, 16, vec![("A", Is(Holds))])];

        assert_eq!(climbed(rounds, 2, 1), (vec!["0/8 A".into(), "1/16 A".into()], vec!["A 1/16 holds".into()]));
    }

    #[test]
    fn complete_round_is_a_better_answer_than_a_limit() {
        let rounds = vec![(0, 8, vec![("A", Cut)]), (0, 16, vec![("A", Limit)]), (1, 16, vec![("A", Limit)])];

        assert_eq!(climbed(rounds, 2, 9).1, [format!("A 0/8 {}", unviolated("A", 8, ""))]);
    }

    #[test]
    fn error_of_a_stopped_round_gives_way_to_each_answer_of_the_next_world() {
        let rounds = vec![(0, 8, vec![("A", Is(Error)), ("B", Is(Error)), ("C", Limit)]), (1, 8, vec![("A", Is(Holds)), ("B", Limit), ("C", Limit)])];

        assert_eq!(climbed(rounds, 2, 9).1, ["A 1/8 holds", "B 1/8 limit", "C 1/8 limit"]);
    }

    #[test]
    fn error_of_a_complete_round_goes_to_the_next_world_without_a_larger_bound() {
        let rounds = vec![(0, 8, vec![("A", Is(Error))]), (1, 16, vec![("A", Limit)])];

        assert_eq!(climbed(rounds, 2, 9), (vec!["0/8 A".into(), "1/16 A".into()], vec!["A 0/8 error".into()]));
    }

    #[test]
    fn complete_round_with_the_last_bound_keeps_its_open_checks() {
        let cut = |bound: usize| (0, bound, vec![("A", Cut)]);

        let (asked, claims) = climbed([8, 16, 32, 64, 128, 256, LAST_BOUND].map(cut).into(), 3, 99);

        assert_eq!(asked.last().unwrap(), "0/512 A");
        assert_eq!(claims, [format!("A 0/512 {}", unviolated("A", LAST_BOUND, ""))]);
    }

    #[test]
    fn search_without_a_bound_answers_only_the_open_checks() {
        let rounds = vec![(0, 8, vec![("A", Is(Holds)), ("B", Limit)])];

        let (asked, claims) = climbed_with(vec![("A", Is(Violated)), ("B", Is(Holds))], rounds, 2, 9);

        assert_eq!(asked, ["0/8 AB"]);
        assert_eq!(claims, ["A 0/8 holds", "B 0/- holds"]);
    }

    #[test]
    fn larger_bound_can_make_a_possible_violation_certain() {
        let rounds = vec![(0, 8, vec![("A", Cut), ("B", Cut)]), (0, 16, vec![("A", Is(Violated)), ("B", Limit)])];

        let (asked, claims) = climbed_with(vec![("A", Is(Possible)), ("B", Is(Possible))], rounds, 1, 9);

        assert_eq!(asked, ["0/8 AB", "0/16 AB"]);
        assert_eq!(claims, ["A 0/16 violated", "B 0/- possible"]);
    }

    #[test]
    fn check_that_makes_no_progress_stays_undetermined_in_its_world() {
        let rounds = vec![(0, 8, vec![("A", Stall), ("B", Cut)]), (0, 16, vec![("B", Stall)])];

        let (asked, claims) = climbed(rounds, 2, 9);

        assert_eq!(asked, ["0/8 AB", "0/16 B"]);
        assert_eq!(claims, ["A 0/8 stall", "B 0/16 stall"]);
    }
}
