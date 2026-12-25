<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VariableRetryLimitWorkflow
{
    private ActivityProxy|Activities $once;
    private ActivityProxy|Activities $often;

    public function __construct()
    {
        $attempts = 1;
        $retry = RetryOptions::new()->withMaximumAttempts($attempts);
        $this->once = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions($retry));
        $this->often = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('VariableRetryLimit')]
    public function run()
    {
        yield $this->once->withdraw('A', 'ref', 10);
        yield $this->often->withdraw('B', 'ref', 10);
    }
}
