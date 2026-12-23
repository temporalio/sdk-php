<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class ThreeItems implements \Countable
{
    public function count(): int
    {
        return 3;
    }
}

#[WorkflowInterface]
final class UnknownCountWorkflow
{
    #[WorkflowMethod('UnknownCount')]
    public function run()
    {
        yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('send', [\count(\json_decode('[1,2]')), \count(new ThreeItems())]);

        return 'done';
    }
}
