use crate::given::*;
use twa::model::tree::{Action, Handler, Mode, Workflow};

pub fn review(is_repaired: bool) -> Workflow {
    const TIMER: usize = 0;
    const INSPECT: usize = 1;
    const REMIND: usize = 2;
    const TELL_STAGE: usize = 3;
    const TELL_REMINDER: usize = 4;
    const TELL_RESULT: usize = 5;
    const ACCEPT: usize = 6;
    const WITHDRAW: usize = 7;
    let free = |line| {
        let ways = vec![until(line, &["isBusy"]), node(line, Action::Break(1))];
        endless(line, choice(line, "busy", &["isBusy"], ways))
    };
    let tell = |line, operation| {
        let catches = vec![catch(&EACH_KIND, vec![])];
        guarded(line, call(line, operation), catches, vec![])
    };
    let command = |line, operation| {
        let body = block([
            free(line),
            write(line + 1, &["isBusy"]),
            call(line + 2, operation),
        ]);
        let finally = write(line + 3, &["isMoved", "isBusy", "running"]);
        guarded(line, body, vec![], finally)
    };
    let last = |line| {
        if is_repaired {
            node(line, Action::WaitForHandlers)
        } else {
            until(line, &["running"])
        }
    };
    let follow = endless(
        10,
        block([
            write(11, &["isMoved"]),
            call(12, INSPECT),
            when(13, "ended", &["state"], node(13, Action::Break(1))),
            when(14, "stage", &["state", "told"], tell(14, TELL_STAGE)),
            when(
                15,
                "noDeadline",
                &["state"],
                block([until(16, &["isMoved"]), node(17, Action::Continue(1))]),
            ),
            until_or_timer(18, &["isMoved"], TIMER),
            free(19),
            when(
                20,
                "moved",
                &["isMoved", "running"],
                node(20, Action::Continue(1)),
            ),
            write(21, &["isBusy"]),
            guarded(22, call(23, REMIND), vec![], write(24, &["isBusy"])),
            when(25, "kind", &["reminder"], tell(25, TELL_REMINDER)),
        ]),
    );
    let body = block([
        follow,
        when(30, "result", &["state", "sawOpen"], tell(30, TELL_RESULT)),
        last(31),
    ]);
    let again = node(33, Action::ThrowAgain);
    let caught = if is_repaired {
        block([last(32), again])
    } else {
        again
    };
    let operations = [
        "timer",
        "inspect",
        "remind",
        "tellStage",
        "tellReminder",
        "tellResult",
        "accept",
        "withdraw",
    ];
    Workflow {
        handlers: vec![
            signal(40, "moved", write(41, &["isMoved"])),
            update(50, "accept", command(51, ACCEPT)),
            update(60, "withdraw", command(61, WITHDRAW)),
        ],
        ..workflow(
            &operations,
            guarded(9, body, vec![catch(&EACH_KIND, caught)], vec![]),
        )
    }
}

pub fn lanes(is_repaired: bool) -> Workflow {
    const TIMER: usize = 0;
    const PLAN: usize = 1;
    const OPEN: usize = 2;
    const CLEAR: usize = 3;
    const CHANGE: usize = 4;
    let last: &[usize] = if is_repaired {
        &[CLEAR, CHANGE]
    } else {
        &[OPEN]
    };
    let new_lane = when(8, "isNew", &["lane", "lanes"], start(8, OPEN));
    let change = choice(
        11,
        "isEmpty",
        &["lane"],
        vec![start(11, CLEAR), start(12, CHANGE)],
    );
    let body = block([
        write(3, &["count"]),
        when(4, "isEnough", &["count"], node(4, Action::Return)),
        call(5, TIMER),
        call(6, PLAN),
        each(7, "plan", &["plan"], new_lane),
        wait(9, Mode::All, &[OPEN]),
        each(10, "plan", &["plan"], change),
        wait(13, Mode::All, last),
    ]);
    let operations = ["timer", "plan", "openLane", "clearLane", "changeLane"];
    workflow(&operations, endless(2, body))
}

pub fn copy_pages(is_repaired: bool) -> Workflow {
    const COPY: usize = 0;
    const MARK: usize = 1;
    const CLOSE: usize = 2;
    const TELL: usize = 3;
    let cleanup = if is_repaired {
        block([fork(6, 0, true, call(6, MARK)), wait_for_scope(6, 0)])
    } else {
        call(6, MARK)
    };
    let caught = block([cleanup, node(7, Action::ThrowAgain)]);
    let copy = guarded(4, call(5, COPY), vec![catch(&EACH_KIND, caught)], vec![]);
    let body = block([
        each(3, "pages", &["input"], copy),
        call(9, CLOSE),
        when(10, "isComplete", &["isComplete"], call(11, TELL)),
    ]);
    workflow(&["copyPage", "markBroken", "closeCopy", "tellOwner"], body)
}

pub fn catalog() -> Workflow {
    const READ: usize = 0;
    const FINISH: usize = 1;
    const FAIL: usize = 2;
    let choose = choice(
        5,
        "page",
        &["page"],
        vec![vec![], node(5, Action::Break(1))],
    );
    let body = block([endless(3, block([call(4, READ), choose])), call(7, FINISH)]);
    let caught = block([call(9, FAIL), node(10, Action::ThrowAgain)]);
    let catches = vec![catch(&[FAILURE], caught)];
    workflow(
        &["readPage", "finish", "fail"],
        guarded(2, body, catches, vec![]),
    )
}

pub fn scan(is_repaired: bool) -> Workflow {
    let each_step = if is_repaired { call } else { start };
    let body = block((0..5).map(|operation| each_step(operation + 2, operation)));
    workflow(&["greet", "scan", "draft", "seal", "badge"], body)
}

pub fn party(is_repaired: bool) -> Workflow {
    const ROOM: usize = 0;
    const BAND: usize = 1;
    const FOOD: usize = 2;
    const FREE_ROOM: usize = 3;
    let cleanup = if is_repaired {
        let inner = block([fork(7, 1, true, call(7, FREE_ROOM)), wait_for_scope(7, 1)]);
        block([fork(7, 0, true, inner), wait_for_scope(7, 0)])
    } else {
        call(7, FREE_ROOM)
    };
    let body = block([
        call(3, ROOM),
        call(4, BAND),
        call(5, FOOD),
        node(6, Action::Return),
    ]);
    let caught = block([cleanup, node(8, Action::ThrowAgain)]);
    let body = guarded(2, body, vec![catch(&EACH_KIND, caught)], vec![]);
    workflow(&["room", "band", "food", "freeRoom"], body)
}

pub fn race() -> Workflow {
    let body = block([start(2, 0), start(3, 1), wait(4, ANY, &[0, 1])]);
    workflow(&["first", "second"], body)
}

pub fn cluster(is_repaired: bool) -> Workflow {
    const TIMER: usize = 0;
    const LOOK_UP: usize = 1;
    const ATTACH: usize = 2;
    let ignored = || vec![catch(&EACH_KIND, vec![])];
    let body = block([
        guarded(4, call(5, LOOK_UP), ignored(), vec![]),
        guarded(6, until_or_timer(7, &["isDown"], TIMER), ignored(), vec![]),
        when(8, "isDown", &["isDown"], node(8, Action::Break(1))),
    ]);
    let last = if is_repaired {
        node(9, Action::WaitForHandlers)
    } else {
        vec![]
    };
    let attach = block([until(21, &["isStarted"]), call(22, ATTACH)]);
    let handlers: Vec<Handler> = vec![
        update(20, "attach", attach),
        signal(30, "start", write(31, &["isStarted"])),
        signal(40, "stop", write(41, &["isDown"])),
    ];
    Workflow {
        handlers,
        ..workflow(
            &["timer", "lookUp", "attachParts"],
            block([until(2, &["isStarted"]), endless(3, body), last]),
        )
    }
}

pub fn queue() -> Workflow {
    let body = block([until(4, &["queue"]), call(5, 0)]);
    let caught = vec![catch(&EACH_KIND, call(7, 1))];
    workflow(
        &["handle", "tellError"],
        endless(2, guarded(3, body, caught, vec![])),
    )
}
