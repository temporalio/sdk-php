use crate::program::{Body, Program};
use twa_ir::engine::ContextId;
use twa_ir::graph::{Base, Nothing, Operand, Place};
use twa_ir::questions::{Touched, touched};
use twa_ir::values::{Bound, Engine};

fn count() -> Place<Nothing> {
    Place { base: Base::Global("count".into()), links: vec![] }
}

fn bound(body: Body<Nothing>) -> Bound {
    let program = Program::new(vec![body]);

    Engine::new(&program, &[program.entry()]).bound()
}

#[test]
fn a_load_reads_a_global_and_a_store_changes_it() {
    let mut run = Body::new("run", &[], &[]);
    run.load(count());
    run.store(count(), Operand::int(1));

    assert_eq!(
        touched(&bound(run)).into_iter().collect::<Vec<_>>(),
        [
            Touched { context: ContextId(0), line: 1, name: "count".into(), is_changed: false },
            Touched { context: ContextId(0), line: 2, name: "count".into(), is_changed: true },
        ]
    );
}
