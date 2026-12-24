<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RunLockedWorkflow
{
    #[WorkflowMethod]
    public function run(bool $cancels)
    {
        $mutex = new Mutex();
        $first = Workflow::runLocked($mutex, static function () {
            yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');

            return 'first';
        });
        $second = Workflow::runLocked($mutex, static fn(): string => 'second');
        if ($cancels) {
            $first->cancel();
        }
        try {
            $result = yield $first;
        } catch (ActivityFailure | CanceledFailure $e) {
            $result = 'failed';
        }

        return [$result, yield $second, $mutex->isLocked()];
    }
}
