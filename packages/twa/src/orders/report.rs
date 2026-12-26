use super::Order;
use super::words::{
    CANCELLED_CLEANUP, LOST_OPERATION, MAYBE, NOT_KNOWN, RUNNING_HANDLER, TOO_LARGE, WHILE,
};
use crate::graph::{Colour, Place};
use crate::model::{Answer, PathStep};
use crate::texts::Texts;

pub fn report(orders: &[Order], texts: &Texts) -> String {
    let with = |colours: &[Colour]| {
        let orders = orders.iter();
        let orders = orders.filter(|order| colours.contains(&order.colour()));
        orders.collect::<Vec<_>>()
    };
    let red = with(&[Colour::Red]);
    let undecided = with(&[Colour::PossiblyRed, Colour::NotKnown]);
    let (red_count, undecided_count) = (red.len(), undecided.len());
    let shown = red.into_iter().chain(undecided);
    let mut blocks: Vec<_> = shown.map(|order| block(order, texts)).collect();
    blocks.push(format!(
        "Workflows: {}. {red_count} red, {undecided_count} undecided, {} green.\n",
        orders.len(),
        orders.len() - red_count - undecided_count,
    ));
    blocks.join("\n")
}

fn block(order: &Order, texts: &Texts) -> String {
    let colour = if order.colour() == Colour::Red {
        "red"
    } else {
        "undecided"
    };
    let mut text = format!("{} is {colour}\n", order.name);
    let sentences = [
        LOST_OPERATION.to_string(),
        running_handler(order.answers()[1]),
        CANCELLED_CLEANUP.to_string(),
    ];
    for (answer, sentence) in order.answers().into_iter().zip(sentences) {
        match answer {
            Answer::None => {}
            Answer::TooLarge => text += &format!("    {TOO_LARGE} {sentence}\n"),
            Answer::Possible(path) => {
                text += &format!("    {MAYBE} {sentence}\n{}", events(order, path, texts));
            }
            Answer::Certain(path) => {
                text += &format!("    {sentence}\n{}", events(order, path, texts));
            }
        }
    }
    if !order.model.not_known.is_empty() {
        text += &format!("    {NOT_KNOWN}\n");
    }
    for (place, reason) in &order.model.not_known {
        let place = &order.model.places[place.0];
        text += &format!("        {}\n            {reason}\n", source(place, texts));
    }
    text
}

fn running_handler(answer: &Answer) -> String {
    match answer {
        Answer::Possible(path) | Answer::Certain(path) => {
            path.last().map_or(RUNNING_HANDLER.to_string(), |last| {
                format!("{WHILE} {}", last.event)
            })
        }
        _ => RUNNING_HANDLER.to_string(),
    }
}

fn events(order: &Order, path: &[PathStep], texts: &Texts) -> String {
    let mut text = String::new();
    let mut last = None;
    for (index, step) in path.iter().enumerate() {
        let place = &order.model.places[step.place.0];
        let Place { file, line } = place;
        let number = index + 1;
        text += &format!("        {number}. {file}:{line} {}\n", step.event);
        if last != Some(step.place) {
            text += &format!("               {}\n", texts.line(place));
        }
        last = Some(step.place);
    }
    text
}

fn source(place: &Place, texts: &Texts) -> String {
    let Place { file, line } = place;
    format!("{file}:{line} {}", texts.line(place))
}
