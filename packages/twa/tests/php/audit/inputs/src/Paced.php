<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Paced
{
    #[WorkflowMethod]
    public function run()
    {
        $version = yield Workflow::getVersion('paced', -1, 1);
        if ($version === 1) {
            yield Workflow::executeActivity('pace', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        } else {
            yield Workflow::executeActivity('tick', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
