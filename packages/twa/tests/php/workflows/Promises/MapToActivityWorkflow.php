<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MapToActivityWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $names = yield Promise::map([Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')], static function (int $value) {
            return Workflow::executeActivity('next', [$value], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
        });

        return [$names, yield Promise::map([], static fn(int $value): int => $value)];
    }
}
