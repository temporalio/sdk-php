<?php

declare(strict_types=1);

namespace Example\Messages;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Deaf
{
    private bool $isReady = false;

    #[WorkflowMethod]
    public function run(bool $isPaid): \Generator
    {
        if ($isPaid) {
            yield Workflow::await(fn() => $this->isReady);
        }
    }

    #[SignalMethod]
    public function ping(): void {}
}
