<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\DataConverter\EncodedValues;
use Temporal\Worker\Transport\Command\Client\Request;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NexusOperationWorkflow
{
    #[WorkflowMethod('NexusOperation')]
    public function run(string $name)
    {
        $context = Workflow::getCurrentContext();
        $start = new Request('ExecuteNexusOperation', [
            'endpoint' => 'greetings',
            'service' => 'Greeting',
            'operation' => 'hello',
            'options' => ['cancellationType' => 0],
            'nexusHeaders' => new \stdClass(),
        ], EncodedValues::fromValues([$name]));
        $result = $context->request($start);
        $started = yield $context->request(new Request('GetNexusOperationStarted', ['id' => $start->getID()]));
        $greeting = yield $result;

        return [$started->getValue(0, 'array'), $greeting->getValue(0, 'string')];
    }
}
