<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PlainValuesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [
            yield Promise::all(['x' => Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), 'y' => 'plain']),
            yield Promise::any([Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), 'first']),
            yield Promise::some([1 => 'one', 2 => Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), 3 => 'three'], 2),
            yield Promise::race([Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), 'won']),
            yield Promise::all([1, 2]),
        ];
    }
}
