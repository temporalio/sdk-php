<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RandomWorkflow
{
    #[WorkflowMethod('Random')]
    public function run()
    {
        yield Workflow::timer(1);

        return [\mt_rand(1, 6), \rand(1, 6), \uniqid(), \mt_rand(1, 6)];
    }
}
