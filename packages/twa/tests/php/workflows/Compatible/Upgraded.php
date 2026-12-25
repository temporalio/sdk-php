<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Upgraded
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        $version = yield Workflow::getVersion('swap', 1, 2);
        if ($version === 2) {
            yield Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
        yield Workflow::executeActivity('beta', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        yield Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
