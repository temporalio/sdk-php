<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RunningHandlerWorkflow
{
    private ActivityProxy|Activities $activities;
    private bool $isStarted = false;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('RunningHandler')]
    public function run()
    {
        yield Workflow::await(fn() => $this->isStarted);

        return 'done';
    }

    #[SignalMethod]
    public function start()
    {
        $this->isStarted = true;

        yield $this->activities->withdraw('A', 'ref', 10);
    }
}
