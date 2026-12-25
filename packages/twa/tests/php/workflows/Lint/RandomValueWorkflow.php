<?php

declare(strict_types=1);

namespace App\Lint;

use Ramsey\Uuid\Uuid;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RandomValueWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [random_int(1, 6), uniqid(), Uuid::uuid4(), Workflow::uuid4()];
    }
}
