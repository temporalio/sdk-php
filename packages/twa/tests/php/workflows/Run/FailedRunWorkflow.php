<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailedRunWorkflow
{
    #[WorkflowMethod]
    public function run(string $step)
    {
        try {
            if ($step === 'return') {
                return Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'string');
            }
            if ($step === 'activity') {
                yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'string');
            } elseif ($step === 'wait') {
                yield Workflow::await(fn() => false);
            } else {
                yield Workflow::timer(1);
            }

            return 'D';
        } catch (CanceledFailure $e) {
            yield Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'string');

            return 'C';
        }
    }

    #[SignalMethod]
    public function fail(bool $application): void
    {
        if ($application) {
            throw new ApplicationFailure('oops', 'bad', true);
        }

        throw new \RuntimeException('err');
    }
}
