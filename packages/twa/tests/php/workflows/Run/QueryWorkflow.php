<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class QueryWorkflow
{
    private bool $done = false;

    #[WorkflowMethod('Query')]
    public function run(): \Generator
    {
        yield Workflow::await(fn(): bool => $this->done);
    }

    #[SignalMethod('finish')]
    public function finish(): void
    {
        $this->done = true;
    }

    #[QueryMethod('done')]
    public function isDone(): bool
    {
        return $this->done;
    }
}
