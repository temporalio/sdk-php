<?php

declare(strict_types=1);

namespace Example\Registered;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Named
{
    private bool $isClosed = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);
        Workflow::registerSignal('vote', function (int $votes): void {
            $this->isClosed = $votes === 7;
        });
        yield Workflow::await(fn() => $this->isClosed);

        return 1;
    }
}
