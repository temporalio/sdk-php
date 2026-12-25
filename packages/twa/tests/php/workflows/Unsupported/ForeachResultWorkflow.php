<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForeachResultWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $nodes = yield Workflow::executeActivity('findNodes', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        $count = 0;
        foreach ($nodes as $node) {
            $count++;
        }

        return $count;
    }
}
