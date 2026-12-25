<?php

declare(strict_types=1);

namespace App\AfterCancel;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FinallyCleanupWorkflow
{
    private $activities;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(1));
    }

    #[WorkflowMethod]
    public function run()
    {
        try {
            yield $this->activities->bookHotel('Ann');
        } finally {
            yield $this->activities->cancelHotel('1', 'Ann');
        }

        return 'done';
    }
}
