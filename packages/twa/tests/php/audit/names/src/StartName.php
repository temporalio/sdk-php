<?php

declare(strict_types=1);

namespace Example\Names;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StartName
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));

        return yield $activities->execute($name);
    }
}
