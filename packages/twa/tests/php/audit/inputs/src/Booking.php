<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Booking
{
    #[WorkflowMethod]
    public function run(Flag $flag)
    {
        yield Workflow::executeActivity('book', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        if ($flag === Flag::AfterAll) {
            yield Workflow::executeActivity('cancel', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
