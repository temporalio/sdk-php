<?php

declare(strict_types=1);

namespace App\Refused;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InvalidNameWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);
        $ÿ = 1;
        $þ = 2;

        return $ÿ;
    }
}
