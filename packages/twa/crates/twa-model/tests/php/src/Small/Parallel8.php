<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Parallel8
{
    #[WorkflowMethod]
    public function run()
    {
        $work = Workflow::newActivityStub(Work::class, ActivityOptions::new()->withStartToCloseTimeout(5));

        yield Promise::all([$work->a(),$work->b(),$work->c(),$work->d(),$work->e(),$work->f(), $work->g(), $work->h(),]);
    }
}
