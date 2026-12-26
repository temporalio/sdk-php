use super::StepId;
use super::inside::Inside;
use super::writer::Writer;
use crate::model::tree::LabelId;
use std::iter::successors;

pub struct Jump {
    pub label: LabelId,
    pub step: StepId,
    pub inside: Inside,
}

#[derive(Clone, Copy)]
pub struct Landing {
    pub label: LabelId,
    pub step: StepId,
    pub inside: Inside,
}

impl Writer<'_> {
    pub fn land_all(&mut self) {
        while let Some(jump) = self.jumps.pop() {
            if let Some(landing) = self.landing_of(&jump) {
                let mut left = self.guards_around(jump.inside);
                let kept = self.guards_around(landing.inside);
                left.retain(|guard| !kept.contains(guard));
                let target = self.leave(&left, landing.step);
                self.code.steps[jump.step].to = vec![target];
            }
        }
    }

    fn landing_of(&self, jump: &Jump) -> Option<Landing> {
        let of_label = |landing: &&Landing| {
            landing.label == jump.label && landing.inside.task == jump.inside.task
        };
        let landings = self.landings.iter().filter(of_label);
        let copies = successors(Some(jump.inside.copy), |copy| self.copies[*copy]);
        let in_copy = |copy| landings.clone().find(|landing| landing.inside.copy == copy);
        let nearest = copies.into_iter().find_map(in_copy);
        nearest.or(landings.clone().next()).copied()
    }
}
