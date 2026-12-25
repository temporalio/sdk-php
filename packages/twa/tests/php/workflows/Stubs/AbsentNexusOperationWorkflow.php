<?php

declare(strict_types=1);

namespace App\Stubs;

use App\Identity\OfferService;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentNexusOperationWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $offers = Workflow::newNexusServiceStub(OfferService::class, NexusOperationOptions::new()->withEndpoint('offers'));

        return yield $offers->accept('A');
    }
}
