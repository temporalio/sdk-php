<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield Promise::all([
            Promise::all(['a' => Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), 'b' => Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')]),
            Promise::any([Workflow::executeActivity('c', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), Promise::race([Workflow::timer(5)->then(static fn(): int => 9)])]),
        ]);
    }
}
