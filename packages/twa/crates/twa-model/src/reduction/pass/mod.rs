use crate::reduction::layer::Layer;
use sorts::Sorts;

mod links;
mod moved;
mod sorts;
mod state;
mod tables;

#[derive(Clone, Debug)]
pub struct Fact {
    pub sort: &'static str,
    pub numbers: String,
}

pub fn module(layers: &[Layer], facts: &[Fact], base: &str) -> String {
    let sorts = Sorts::new(layers);
    let forms: Vec<_> = layers.iter().flat_map(|layer| layer.forms).collect();
    let names = |prefix: &str, parameters: &str| forms.iter().map(|(name, _)| format!("{prefix}_{name}({parameters})")).collect::<Vec<_>>().join(", ");
    let links: String = forms.iter().map(|(name, form)| links::operator(name, form, &sorts)).collect();
    let moved: String = forms.iter().map(|(name, form)| moved::operator(name, form, &sorts)).collect();

    format!(
        "---- MODULE Reduction ----\nEXTENDS {base}\n\nRECURSIVE {}, {}\n\n{links}{}{moved}{}\n====\n",
        names("Links", "_"),
        names("Moved", "_, _"),
        tables::closure(layers, &sorts),
        state::operator(layers, facts, &sorts),
    )
}
