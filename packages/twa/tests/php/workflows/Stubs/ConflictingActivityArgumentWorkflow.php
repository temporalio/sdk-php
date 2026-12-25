<?php

declare(strict_types=1);

namespace App\Stubs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConflictingActivityArgumentWorkflow
{
    #[WorkflowMethod]
    public function run(string $id)
    {
        $tickets = Workflow::newActivityStub(TicketActivity::class, ActivityOptions::new()->withStartToCloseTimeout(5));

        return yield $tickets->pay($id, id: 'other');
    }
}
