<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayNexusStub
{
    private object $service;

    public function __construct()
    {
        $this->service = Workflow::newUntypedNexusServiceStub(NexusOperationOptions::new());
    }

    #[WorkflowMethod]
    public function run()
    {
        if (Workflow::isReplaying()) {
            $this->service->execute('send');
        }
    }
}
