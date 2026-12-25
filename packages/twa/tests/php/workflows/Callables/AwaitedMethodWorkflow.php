<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitedMethodWorkflow
{
    private bool $isReady = false;

    #[WorkflowMethod]
    public function run()
    {
        Workflow::async(function () {
            yield Workflow::timer(1);
            $this->isReady = true;
        });
        yield Workflow::await([$this, 'isReady']);
        yield Workflow::await($this->isReady(...));

        return $this->isReady;
    }

    public function isReady(): bool
    {
        return $this->isReady;
    }
}
