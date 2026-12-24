<?php

declare(strict_types=1);

namespace App\Stubs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CaughtAbsentActivityMethodWorkflow
{
    #[WorkflowMethod]
    public function run(string $id)
    {
        $tickets = Workflow::newActivityStub(TicketActivity::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        try {
            yield $tickets->buy($id);
        } catch (\Throwable) {
            return 'none';
        }

        return 'bought';
    }
}
