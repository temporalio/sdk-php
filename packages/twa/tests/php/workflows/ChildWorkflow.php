<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildWorkflow
{
    private ?string $message = null;

    #[WorkflowMethod('Child')]
    public function run(string $name)
    {
        yield Workflow::await(fn(): bool => $this->message !== null);

        return $name . ': ' . $this->message;
    }

    #[SignalMethod]
    public function unblock(string $message): void
    {
        $this->message = $message;
    }
}
