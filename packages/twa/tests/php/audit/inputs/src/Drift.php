<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Drift
{
    #[WorkflowMethod]
    public function run()
    {
        $version = yield Workflow::getVersion('drift', -1, 1);
        if ($version === 1) {
            yield Workflow::executeActivity('steer', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        } else {
            Workflow::executeActivity('coast', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
