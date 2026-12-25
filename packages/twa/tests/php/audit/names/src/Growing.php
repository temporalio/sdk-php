<?php

declare(strict_types=1);

namespace Example\Names;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Growing
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $name = 'step';
        for ($round = 0; $round < 2; $round++) {
            yield $activities->execute($name);
            $name .= '_again';
        }

        return 'done';
    }
}
