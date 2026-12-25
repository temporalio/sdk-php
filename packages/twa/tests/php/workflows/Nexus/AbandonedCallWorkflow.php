<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbandonedCallWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()
                ->withEndpoint('greetings')
                ->withService('GreetingService')
                ->withCancellationType(NexusOperationCancellationType::Abandon),
        );
        $started = false;
        $scope = Workflow::async(static function () use ($stub, &$started): \Generator {
            $handle = yield $stub->start('greet', ['Ann'], 'string');
            $started = true;
            yield $handle->getResult();
        });
        yield Workflow::await(static function () use (&$started): bool {
            return $started;
        });
        $timer = Workflow::timer(60);
        yield Workflow::timer(1);
        $scope->cancel();
        yield $timer;
    }
}
