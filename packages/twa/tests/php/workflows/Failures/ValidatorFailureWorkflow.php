<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ValidatorFailureWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->done);

        return 'done';
    }

    private bool $done = false;

    #[SignalMethod]
    public function finish(): void
    {
        $this->done = true;
    }

    #[UpdateMethod]
    public function change(string $mode): string
    {
        return $mode;
    }

    #[UpdateValidatorMethod(forUpdate: 'change')]
    public function check(string $mode): void
    {
        throw new ApplicationFailure('no', 'Declined', true);
    }
}
