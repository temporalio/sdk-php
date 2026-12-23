<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ContinueAsNewWorkflow
{
    #[WorkflowMethod('ContinueAsNew')]
    public function run(int $page, int $last)
    {
        yield Workflow::executeActivity('process', [$page], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');

        if ($page === $last) {
            return $page;
        }

        return yield Workflow::continueAsNew('ContinueAsNew', [$page + 1, $last]);
    }
}
