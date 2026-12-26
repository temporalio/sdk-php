use std::collections::BTreeSet;
use twa::kind::Kind::{
    Database, File, Host, Identifier, Network, NotForWorkflows, Order, Output, Process, Random,
    Scheduler, SharedState, Time, Wait,
};
use twa::kind::{Infection, Kind};
use twa::temporal::go::{infection, rows};
use twa::temporal::infected::{covers, is_a_group};

fn kinds(names: &[&str]) -> Vec<Option<Kind>> {
    let infections = names.iter().map(|name| infection(name));
    infections.map(|it| it.map(|it| it.kind)).collect()
}

#[test]
fn the_table_of_workflowcheck_is_infected() {
    let of_a_call = |kind| Some(Infection::of_a_call(kind));
    let of_a_variable = |kind| Some(Infection::of_a_variable(kind));
    assert_eq!(infection("time.Now"), of_a_call(Time));
    assert_eq!(infection("time.Sleep"), of_a_call(Wait));
    assert_eq!(infection("math/rand.globalRand"), of_a_call(Random));
    assert_eq!(infection("crypto/rand.Reader"), of_a_variable(Random));
    assert_eq!(infection("os.Stdin"), of_a_variable(File));
    assert_eq!(infection("os.Stdout"), of_a_variable(Output));
    assert_eq!(infection("os.Stderr"), of_a_variable(Output));
}

#[test]
fn a_construct_with_a_random_result_is_infected() {
    let of_a_construct = |kind| Some(Infection::of_a_construct(kind));
    assert_eq!(infection("go statement"), of_a_construct(Scheduler));
    assert_eq!(infection("channel send"), of_a_construct(Scheduler));
    assert_eq!(infection("channel receive"), of_a_construct(Scheduler));
    assert_eq!(infection("channel range"), of_a_construct(Scheduler));
    assert_eq!(infection("map range"), of_a_construct(Order));
    assert_eq!(infection("maps.Keys:12.9"), of_a_construct(Order));
    assert_eq!(infection("maps.Values:20.9"), of_a_construct(Order));
    assert_eq!(infection("maps.All:3.9"), of_a_construct(Order));
}

#[test]
fn a_function_that_workflowcheck_does_not_know_is_infected() {
    let names = [
        "math/rand/v2.globalRand",
        "time.After",
        "github.com/google/uuid.New",
        "os.Getenv",
        "os.Setenv",
        "os.ReadFile",
        "os.Exit",
        "net/http.Get",
        "database/sql.Open",
        "(*sync.WaitGroup).Go",
        "(*golang.org/x/sync/errgroup.Group).Go",
        "(*sync.Map).Range",
        "(reflect.Value).MapRange",
        "(reflect.Value).MapKeys",
        "encoding/json/v2.Marshal",
    ];
    let expected = [
        Random,
        Time,
        Identifier,
        Host,
        SharedState,
        File,
        Process,
        Network,
        Database,
        Scheduler,
        Scheduler,
        Order,
        Order,
        Order,
        Order,
    ];
    assert_eq!(kinds(&names), expected.map(Some));
}

#[test]
fn a_method_is_infected_with_and_without_a_pointer() {
    let names = [
        "(*net/http.Client).Do",
        "(*database/sql.DB).QueryContext",
        "(*os/exec.Cmd).Run",
        "(go.temporal.io/sdk/client.Client).ExecuteWorkflow",
        "(go.temporal.io/sdk/internal.WorkflowRun).Get",
    ];
    let expected = [Network, Database, Process, Network, Network];
    assert_eq!(kinds(&names), expected.map(Some));
}

#[test]
fn a_part_of_the_sdk_that_is_not_for_workflows_is_infected() {
    let names = [
        "go.temporal.io/sdk/activity.GetInfo",
        "go.temporal.io/sdk/activity.RecordHeartbeat",
        "go.temporal.io/sdk/worker.New",
        "(go.temporal.io/sdk/worker.Worker).Run",
    ];
    assert_eq!(kinds(&names), [Some(NotForWorkflows); 4]);
}

#[test]
fn the_part_of_the_sdk_for_workflows_is_not_infected() {
    let names = [
        "go.temporal.io/sdk/activity.IsActivity",
        "go.temporal.io/sdk/client.NewLazyClient",
        "(go.temporal.io/sdk/client.Client).GetWorkflow",
        "(go.temporal.io/sdk/internal.WorkflowRun).GetID",
        "(go.temporal.io/sdk/internal.Future).Get",
        "(go.temporal.io/sdk/log.Logger).Info",
        "(go.temporal.io/sdk/converter.EncodedValue).Get",
        "go.temporal.io/sdk/workflow.Now",
        "go.temporal.io/sdk/workflow.NewTimer",
    ];
    assert_eq!(kinds(&names), [None; 9]);
}

#[test]
fn an_equal_name_in_a_different_package_is_not_infected() {
    let names = [
        "example.com/news/time.Now",
        "(example.com/news/app.Client).Do",
        "(time.Time).After",
        "(*math/rand.Rand).Intn",
        "github.com/google/uuid.NewSHA1",
        "(*example.com/news/app.List[T]).Get",
        "main",
    ];
    assert_eq!(kinds(&names), [None; 7]);
}

#[test]
fn no_function_has_two_rows() {
    let names = rows().flat_map(|(_, owner, row)| row.names().map(move |name| (owner, name)));
    let names: Vec<_> = names.collect();
    let is_covered = |(row, (owner, name)): &(usize, &(&str, &str))| {
        names.iter().enumerate().any(|(other, (of, group))| {
            let is_the_same = name == group || is_a_group(group) && covers(group, name);
            other != *row && of == owner && is_the_same
        })
    };
    let covered = names.iter().enumerate().filter(is_covered);
    let covered: BTreeSet<_> = covered.map(|(_, name)| name).collect();
    assert_eq!(covered, BTreeSet::new());
}
