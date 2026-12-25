<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Request
{
    #[WorkflowMethod]
    public function run(array $request)
    {
        yield Workflow::executeActivity('pack', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        if (($request['rush'] ?? false) === true) {
            yield Workflow::executeActivity('expedite', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
