<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FinallyActivityWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            $value = yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')->finally(static fn() => Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'));
        } catch (\Throwable $e) {
            $value = 'failed';
        }
        yield Workflow::executeActivity('c', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');

        return $value;
    }
}
