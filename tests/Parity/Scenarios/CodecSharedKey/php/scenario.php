<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\CodecSharedKey\Php;

use Carbon\CarbonInterval;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\JsonConverter;
use Temporal\DataConverter\NullConverter;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

require_once __DIR__ . '/codec.php';

const INPUT = 'secret-input';

#[WorkflowInterface]
final class CodecSharedKeyWorkflow
{
    #[WorkflowMethod(name: 'Parity_CodecSharedKey')]
    public function run(string $input): string
    {
        return "{$input}:processed";
    }
}

function parity_php_data_converter(): DataConverterInterface
{
    return new DataConverter(new NullConverter(), new EncryptedJsonConverter(), new JsonConverter());
}

function parity_php_register(WorkerInterface $worker): void
{
    $worker->registerWorkflowTypes(CodecSharedKeyWorkflow::class);
}

function parity_php_run(WorkflowClientInterface $client, string $taskQueue): string
{
    $workflowId = 'codec-shared-key-php-' . \bin2hex(\random_bytes(6));

    $stub = $client->newUntypedWorkflowStub(
        'Parity_CodecSharedKey',
        WorkflowOptions::new()
            ->withWorkflowId($workflowId)
            ->withTaskQueue($taskQueue)
            ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
    );

    $client->start($stub, INPUT);
    $result = $stub->getResult('string');
    if ($result !== INPUT . ':processed') {
        throw new \RuntimeException('unexpected: ' . \var_export($result, true));
    }

    return $workflowId;
}
