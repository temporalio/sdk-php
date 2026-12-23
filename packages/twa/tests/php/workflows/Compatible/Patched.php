<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Patched
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        $version = yield Workflow::getVersion('swap', Workflow::DEFAULT_VERSION, 1);
        if ($version === Workflow::DEFAULT_VERSION) {
            yield Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
            yield Workflow::executeActivity('beta', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        } else {
            yield Workflow::executeActivity('beta', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
            yield Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
    }
}
