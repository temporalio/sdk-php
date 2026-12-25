<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CallbacksWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $first = Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
        $second = Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
        $log = [];
        $log[] = yield $first
            ->then(static fn(int $value): int => $value + 1, static fn(\Throwable $e): string => 'failed')
            ->then(null, static fn(\Throwable $e): string => 'never');
        $log[] = yield $second
            ->catch(static fn(\LogicException $e): string => 'other class')
            ->catch(static fn(ActivityFailure $e): string => 'activity');
        $log[] = yield $first->otherwise(static fn(\Throwable $e): string => 'older name');

        return $log;
    }
}
