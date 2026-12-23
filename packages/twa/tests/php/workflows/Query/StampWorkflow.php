<?php

declare(strict_types=1);

namespace App\Query;

use Temporal\Workflow;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StampWorkflow
{
    private int $stamp = 0;

    #[WorkflowMethod('Stamp')]
    public function run(): \Generator
    {
        $this->stamp = yield Workflow::sideEffect(static fn(): int => \random_int(1, 1000));

        return 'done';
    }

    #[QueryMethod('stamp')]
    public function stamp(): int
    {
        return $this->stamp;
    }
}
