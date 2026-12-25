<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SignalPanicWorkflow
{
    #[WorkflowMethod]
    public function run(string $wait): \Generator
    {
        if ($wait === 'timer') {
            yield Workflow::timer(1);
        } elseif ($wait === 'activity') {
            yield Workflow::executeActivity('job', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        } else {
            yield Workflow::await(fn() => false);
        }
    }

    #[SignalMethod]
    public function go(): void
    {
        throw new \ArithmeticError('panic');
    }
}
