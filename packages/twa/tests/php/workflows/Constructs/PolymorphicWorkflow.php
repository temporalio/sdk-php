<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PolymorphicWorkflow
{
    #[WorkflowMethod('Polymorphic')]
    public function run(string $name, bool $isPolite)
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        $hello = Workflow::newActivityStub(HelloActivities::class, $options);
        $bye = Workflow::newActivityStub(ByeActivities::class, $options);
        $first = $isPolite ? $hello : $bye;
        $results = [yield $first->compose($name)];
        foreach ([$bye, $hello] as $step) {
            $results[] = yield $step->compose($name);
        }

        return $results;
    }
}
