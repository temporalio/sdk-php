use crate::not_checked::NotChecked;
use crate::report::Report;
use twa_php::index::Index;
use twa_temporal::workflow::Workflow;

pub fn checked(index: &Index, class: &str) -> Result<Option<Report>, NotChecked> {
    match Workflow::of(index, class) {
        Ok(Some(workflow)) => Ok(Some(Report::of(index, &workflow))),
        Ok(None) => NotChecked::without_start(index, class).map_or(Ok(None), Err),
        Err(missing) => Err(NotChecked::missing(index, class, &missing)),
    }
}
