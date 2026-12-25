<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TryInDelegateWorkflow
{
    #[WorkflowMethod('TryInDelegate')]
    public function run()
    {
        $result = yield from $this->pay();

        return $result;
    }

    private function pay(): \Generator
    {
        try {
            yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        } catch (ActivityFailure) {
            return 'declined';
        }

        return 'paid';
    }
}
