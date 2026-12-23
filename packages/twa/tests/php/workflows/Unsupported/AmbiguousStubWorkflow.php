<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class StubLike
{
    public function execute(string $name): string
    {
        return $name;
    }
}

#[WorkflowInterface]
final class AmbiguousStubWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $target = new StubLike();
        $target->execute('a');
        $target = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $target->execute('b');

        return 'done';
    }
}
