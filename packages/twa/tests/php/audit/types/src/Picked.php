<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Picked
{
    #[WorkflowMethod]
    public function run()
    {
        $first = yield Workflow::executeActivity('pick', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'true');
        if ($first === false) {
            yield Workflow::executeActivity('falseForTrue', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
        $second = yield Workflow::executeActivity('pick', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'false');
        if ($second === true) {
            yield Workflow::executeActivity('trueForFalse', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }

        return 1;
    }
}
