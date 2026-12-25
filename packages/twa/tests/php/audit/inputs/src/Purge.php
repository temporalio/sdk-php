<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Purge
{
    #[WorkflowMethod]
    public function run()
    {
        $ids = yield Workflow::executeActivity('trashed', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'array');
        foreach ($ids as $id) {
            yield Workflow::executeActivity('purge', [$id], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
