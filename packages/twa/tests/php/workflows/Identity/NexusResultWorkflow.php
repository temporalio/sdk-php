<?php

declare(strict_types=1);

namespace App\Identity;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NexusResultWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $offer = Workflow::newNexusServiceStub(OfferService::class, NexusOperationOptions::new()->withEndpoint('offers'))->offer('A');
        $first = yield $offer;
        $first->account = 'changed';
        $second = yield $offer;

        return [$first->account, $second->account, $first === $second];
    }
}
