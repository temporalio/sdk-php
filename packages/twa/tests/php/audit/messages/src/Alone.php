<?php

declare(strict_types=1);

namespace Example\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Alone
{
    private bool $done = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->done);

        return 1;
    }
}
