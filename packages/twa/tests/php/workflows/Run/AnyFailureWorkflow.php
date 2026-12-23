<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AnyFailureWorkflow
{
    #[WorkflowMethod]
    public function run(string $mode): \Generator
    {
        try {
            if ($mode === 'empty') {
                return yield Promise::any([]);
            }

            $options = ActivityOptions::new()->withStartToCloseTimeout(5);

            return yield Promise::any([
                Workflow::executeActivity('a', [], $options, 'int'),
                Workflow::executeActivity('b', [], $options, 'int'),
            ]);
        } catch (\Throwable $e) {
            if ($mode === 'count') {
                return count($e);
            }

            return $e->getMessage();
        }
    }
}
