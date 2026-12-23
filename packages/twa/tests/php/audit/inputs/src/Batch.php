<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Batch
{
    #[WorkflowMethod]
    public function run(string ...$names)
    {
        yield Workflow::executeActivity('pack', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        if (count($names) > 1) {
            yield Workflow::executeActivity('expedite', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
