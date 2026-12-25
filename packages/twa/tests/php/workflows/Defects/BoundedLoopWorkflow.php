<?php

declare(strict_types=1);

namespace App\Defects;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BoundedLoopWorkflow
{
    private ActivityProxy|Activities $activities;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod]
    public function run(): \Generator
    {
        for ($i = 1; $i <= 3; $i++) {
            yield $this->activities->validate('A', 'ref', $i);
        }
        yield $this->activities->release('B', 'ref', 0);

        return 'done';
    }
}
