use super::USAGE;
use twa::command_line_integer;

type Limits = (Vec<String>, Option<u64>, Option<u32>);

pub(super) fn limits(arguments: &[String]) -> Result<Limits, String> {
    let (mut seconds, mut memory) = (None, None);
    let mut rest = vec![];
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--seconds" => seconds = Some(command_line_integer("seconds", arguments.next().ok_or(USAGE)?)?),
            "--memory" => memory = Some(command_line_integer("memory", arguments.next().ok_or(USAGE)?)?),
            _ => rest.push(argument.clone()),
        }
    }

    Ok((rest, seconds, memory))
}
