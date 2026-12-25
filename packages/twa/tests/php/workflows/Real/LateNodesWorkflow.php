<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateNodesWorkflow
{
    private array $nodes;

    #[WorkflowMethod]
    public function run(string $job)
    {
        yield Workflow::timer(1);
        $this->nodes = ['a' => $job, 'b' => null];
        yield Workflow::timer(1);

        return array_keys(array_filter($this->nodes, static fn($owner) => $owner === $job));
    }
}
