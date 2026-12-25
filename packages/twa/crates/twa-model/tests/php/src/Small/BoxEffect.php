<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BoxEffect
{
    #[WorkflowMethod]
    public function run()
    {
        $old = new Box(1);
        yield Workflow::timer($old->size);
        $box = yield Workflow::sideEffect(static fn() => new Box(2));
        yield Workflow::timer($box->size);
    }
}
