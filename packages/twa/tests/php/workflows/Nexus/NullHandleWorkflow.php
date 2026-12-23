<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullHandleWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()->withEndpoint('greetings')->withService('GreetingService'),
        );
        $handle = null;
        Workflow::async(static function () use ($stub, &$handle): \Generator {
            $handle = yield $stub->start('greet', ['Ann'], 'string');
        });
        try {
            $handle->getResult();
        } catch (\Error $error) {
            yield Workflow::await(static function () use (&$handle): bool {
                return $handle !== null;
            });

            return [$error->getMessage(), yield $handle->getResult()];
        }

        return [];
    }
}
