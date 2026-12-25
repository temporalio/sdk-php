<?php

declare(strict_types=1);

namespace App\Compatible;

use App\Nexus\GreetingService;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OtherServiceNexus
{
    #[WorkflowMethod('CompatibleNexus')]
    public function run(): \Generator
    {
        $stub = Workflow::newNexusServiceStub(
            GreetingService::class,
            NexusOperationOptions::new()
                ->withEndpoint('greetings')
                ->withService('Farewell')
                ->withCancellationType(NexusOperationCancellationType::WaitCompleted),
        );
        $scope = Workflow::async(static fn(): \Generator => yield $stub->greet('Ann'));
        yield Workflow::timer(1);
        $scope->cancel();
        yield Workflow::timer(1);
    }
}
