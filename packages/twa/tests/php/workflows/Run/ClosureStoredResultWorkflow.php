<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosureStoredResultWorkflow
{
    private $result = null;

    #[WorkflowMethod('ClosureStoredResult')]
    public function run()
    {
        yield from $this->apply(fn (): int => 4);

        return $this->result;
    }

    private function apply(\Closure $step): \Generator
    {
        yield Workflow::timer(1);
        $this->result = $step();
    }
}
