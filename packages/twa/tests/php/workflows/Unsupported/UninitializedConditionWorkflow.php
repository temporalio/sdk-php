<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UninitializedConditionWorkflow
{
    private ?string $note;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => 1 === 1 && $this->note !== null);

        return $this->note;
    }

    #[SignalMethod]
    public function write(string $note): void
    {
        $this->note = $note;
    }
}
