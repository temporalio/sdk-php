use super::{Asked, Found, Packages, package};
use crate::sdk;
use twa_ir::effect::Read;
use twa_ir::engine::ContextId;
use twa_ir::graph::Line;
use twa_ir::questions::Reading;

const ARGUMENT: &str = "an argument that is not known";
const CONSTRUCTOR: &str = "::__construct";
const NO_DATE: &str = "An argument with no full date reads the clock, and the time is different in a replay. Use Workflow::now().";

pub fn found(asked: &Asked, packages: Packages<'_>) -> Vec<Found> {
    let left = package::left(asked, packages);
    let is_kept = |reading: &&Reading| {
        let is_repeated = reading.read == Read::Pause || !asked.only_in_queries.contains(&reading.context);
        let stays = package::gives_a_value(reading.read) && packages(reading.context);

        is_repeated && (!stays || left.contains(&(reading.context, reading.line, reading.row.to_string())))
    };
    let own = asked.reads.found.iter().filter(|reading| reading.read != Read::Environment && sdk::method(&reading.row).is_none());

    own.filter(is_kept).filter_map(read).collect()
}

fn read(reading: &Reading) -> Option<Found> {
    let found = of(reading.context, reading.line, construct(&reading.row), reading.read)?;
    if reading.is_certain {
        return Some(found);
    }
    let message = if reading.read == Read::Clock { NO_DATE } else { found.message };

    Some(Found { unknown: Some(ARGUMENT.into()), message, ..found })
}

pub fn of(context: ContextId, line: Line, construct: String, read: Read) -> Option<Found> {
    let (reason, message) = match read {
        Read::Clock => ("wall clock", "The time is different in a replay. Use Workflow::now()."),
        Read::Pause => ("blocking sleep", "It stops the worker process and all its workflows. Use yield Workflow::timer()."),
        Read::Random => ("random value", "The value is different in a replay. Use Workflow::uuid7() or Workflow::sideEffect()."),
        Read::Input => ("input", "The data can be different in a replay. Read it in an activity."),
        Read::Output => ("output", "Each replay does it again. Use an activity, or Workflow::getLogger() for a log."),
        Read::Environment => ("environment", "The value can be different in another worker process. Read it in an activity."),
        Read::SharedState => {
            ("shared state", "All workflows of the worker process use the same data, and a replay finds it changed. Keep the data in the workflow object.")
        }
        Read::TimeZone | Read::Setting => return None,
    };

    Some(Found { is_of_process: matches!(read, Read::Environment | Read::SharedState), ..Found::new(context, line, construct, reason, message) })
}

pub(super) fn construct(row: &str) -> String {
    match row.strip_suffix(CONSTRUCTOR) {
        Some(class) => format!("new {class}()"),
        None => format!("{row}()"),
    }
}
