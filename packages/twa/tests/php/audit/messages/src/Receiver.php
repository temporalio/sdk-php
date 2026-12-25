<?php

declare(strict_types=1);

namespace Example\Messages;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Receiver
{
    private bool $received = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->received);

        return 1;
    }

    #[SignalMethod]
    public function deliver(Box $box): void
    {
        $box->open();
        $this->received = true;
    }
}
