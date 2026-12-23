<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UntypedLengthWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stub = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $value = yield $stub->execute('lookup', []);

        return strlen($value);
    }
}
