<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Exception\Failure\ServerFailure;
use Temporal\Exception\Failure\TerminatedFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NexusKindWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()->withEndpoint('greetings')->withService('GreetingService')->withScheduleToCloseTimeout(10),
        );
        try {
            return yield $stub->execute('greet', ['Ann'], 'string');
        } catch (NexusOperationFailure $error) {
            $cause = $error->getPrevious();

            return match (true) {
                $cause instanceof ApplicationFailure => 'application',
                $cause instanceof TimeoutFailure => 'timeout',
                $cause instanceof HandlerException => 'handler',
                $cause instanceof TerminatedFailure => 'terminated',
                $cause instanceof CanceledFailure => 'canceled',
                $cause instanceof ServerFailure => 'server',
            };
        }
    }
}
