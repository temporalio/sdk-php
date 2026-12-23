<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OpenActivityWorkflow
{
    private ActivityProxy|Activities $activities;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('OpenActivity')]
    public function run()
    {
        $withdrawal = $this->activities->withdraw('A', 'ref', 10);

        return 'done';
    }
}
