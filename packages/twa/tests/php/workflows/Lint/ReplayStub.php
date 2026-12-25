<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Activity\ActivityInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayStub
{
    private object $activity;

    public function __construct()
    {
        $this->activity = Workflow::newActivityStub(SendActivity::class);
    }

    #[WorkflowMethod]
    public function run()
    {
        if (Workflow::isReplaying()) {
            $this->activity->send();
        }
    }
}

#[ActivityInterface]
interface SendActivity
{
    public function send();
}
