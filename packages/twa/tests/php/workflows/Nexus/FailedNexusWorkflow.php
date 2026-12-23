<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailedNexusWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()->withEndpoint('greetings')->withService('GreetingService'),
        );
        $step = 'start';
        try {
            $handle = yield $stub->start('greet', ['Ann'], 'string');
            $step = 'result';
            yield $handle->getResult();
        } catch (NexusOperationFailure $failure) {
            return [
                $step,
                $failure->getOriginalMessage(),
                $failure->getEndpoint(),
                $failure->getService(),
                $failure->getOperation(),
                $failure->getOperationToken(),
                $failure->getPrevious() instanceof ApplicationFailure,
                $failure->getPrevious()->getOriginalMessage(),
            ];
        }

        return ['done'];
    }
}
