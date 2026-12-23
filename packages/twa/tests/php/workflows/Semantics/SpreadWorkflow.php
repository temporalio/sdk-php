<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SpreadWorkflow
{
    #[WorkflowMethod('Spread')]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        [$first, $second] = yield Promise::all([
            Workflow::executeActivity('left', [], $options, 'int'),
            Workflow::executeActivity('right', [], $options, 'int'),
        ]);
        $base = ['a' => $first, 'b' => 1];
        $merged = [...$base, 'x', ...['b' => $second], 'c' => 3];

        return [$merged, \array_keys($merged)];
    }
}
