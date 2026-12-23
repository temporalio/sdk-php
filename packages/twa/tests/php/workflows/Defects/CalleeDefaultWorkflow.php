<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CalleeDefaultWorkflow
{
    private const RATE = 5;

    #[WorkflowMethod]
    public function run()
    {
        return Pricing::price(2);
    }
}
