<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedUnknownWorkflow
{
    #[WorkflowMethod('NamedUnknown')]
    public function run()
    {
        $steps = Workflow::newActivityStub(NamedSteps::class, ActivityOptions::new()->withStartToCloseTimeout(5));

        return yield $steps->finish('a', 2, retries: 3);
    }
}
