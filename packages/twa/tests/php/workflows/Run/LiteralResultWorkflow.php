<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LiteralResultWorkflow
{
    #[WorkflowMethod('LiteralResult')]
    public function run()
    {
        $flags = Workflow::newActivityStub(Flags::class, ActivityOptions::new()->withStartToCloseTimeout(3));

        return [yield $flags->on(), yield $flags->off()];
    }
}
