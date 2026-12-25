<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClassStringWorkflow
{
    #[WorkflowMethod('ClassString')]
    public function run()
    {
        return yield $this->steps(ClassStringSteps::class)->step();
    }

    private function steps(string $activity): ActivityProxy
    {
        return Workflow::newActivityStub($activity, ActivityOptions::new()->withStartToCloseTimeout(5));
    }
}
