<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Activity\ActivityCancellationType;
use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ActivityWaitCancellationCompletedWorkflow
{
    #[WorkflowMethod]
    public function run(bool $isLate)
    {
        $scope = Workflow::async(static fn() => yield Workflow::executeActivity(
            'a',
            [],
            ActivityOptions::new()->withStartToCloseTimeout(5)->withCancellationType(ActivityCancellationType::WaitCancellationCompleted),
            'int',
        ));
        if ($isLate) {
            yield Workflow::timer(1);
        }
        $scope->cancel();
        try {
            return yield $scope;
        } catch (CanceledFailure | ActivityFailure $e) {
            return $e::class;
        }
    }
}
