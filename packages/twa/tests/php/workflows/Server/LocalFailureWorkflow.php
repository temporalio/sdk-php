<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Activity\LocalActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LocalFailureWorkflow
{
    #[WorkflowMethod('Lab_LocalFailure')]
    public function run()
    {
        $local = Workflow::newActivityStub(
            LabLocalActivity::class,
            LocalActivityOptions::new()->withStartToCloseTimeout(30)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)),
        );
        try {
            return yield $local->fail();
        } catch (ActivityFailure) {
            return 'ActivityFailure';
        } catch (ApplicationFailure) {
            return 'ApplicationFailure';
        }
    }
}
