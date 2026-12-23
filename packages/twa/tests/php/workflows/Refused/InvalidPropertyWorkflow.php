<?php

declare(strict_types=1);

namespace App\Refused;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InvalidPropertyWorkflow
{
    public int $ÿ = 1;
    public int $þ = 2;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);

        return 1;
    }
}
