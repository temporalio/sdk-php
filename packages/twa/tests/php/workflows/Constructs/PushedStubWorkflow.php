<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PushedStubWorkflow
{
    #[WorkflowMethod('PushedStub')]
    public function run(string $name)
    {
        $stubs = [];
        $stubs[] = Workflow::newActivityStub(HelloActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $results = [];
        foreach ($stubs as $stub) {
            $results[] = yield $stub->compose($name);
        }

        return $results;
    }
}
