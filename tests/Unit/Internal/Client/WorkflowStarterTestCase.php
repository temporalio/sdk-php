<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Client;

use Temporal\Api\Workflowservice\V1\StartWorkflowExecutionRequest;
use Temporal\Api\Workflowservice\V1\StartWorkflowExecutionResponse;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\DataConverter\DataConverter;
use Temporal\Internal\Client\WorkflowStarter;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Support\DateInterval;

/**
 * @internal
 *
 */
#[\Testo\Codecov\Covers(\Temporal\Internal\Client\WorkflowStub::class)]
final class WorkflowStarterTestCase
{
    private const NAMESPACE = 'test-namespace';
    private const IDENTITY = 'test-identity';
    private const WORKFLOW_RUN_ID = 'test-run-id';

    /**
     * @link https://github.com/temporalio/sdk-php/issues/387
     */
    #[\Testo\Test]
    public function testDelayIsNullIfNotSpecified(): void
    {
        $options = new WorkflowOptions();

        $request = $this->startRequest('test-workflow', $options);

        \Testo\Assert::null($request->getWorkflowStartDelay());
    }

    #[\Testo\Test]
    public function testDelayIsNullIfEmpty(): void
    {
        $options = (new WorkflowOptions())->withWorkflowStartDelay(0);

        $request = $this->startRequest('test-workflow', $options);

        \Testo\Assert::null($request->getWorkflowStartDelay());
    }

    #[\Testo\Test]
    public function testDelayIfSpecifiedSeconds(): void
    {
        $options = (new WorkflowOptions())->withWorkflowStartDelay(10);

        $request = $this->startRequest('test-workflow', $options);

        \Testo\Assert::notNull($request->getWorkflowStartDelay());
        \Testo\Assert::same($request->getWorkflowStartDelay()->getSeconds(), 10);
        \Testo\Assert::same($request->getWorkflowStartDelay()->getNanos(), 0);
    }

    #[\Testo\Test]
    public function testDelayIfSpecifiedNanos(): void
    {
        $options = (new WorkflowOptions())
            ->withWorkflowStartDelay(DateInterval::parse(42, DateInterval::FORMAT_MICROSECONDS));

        $request = $this->startRequest('test-workflow', $options);

        \Testo\Assert::notNull($request->getWorkflowStartDelay());
        \Testo\Assert::same($request->getWorkflowStartDelay()->getSeconds(), 0);
        \Testo\Assert::same($request->getWorkflowStartDelay()->getNanos(), 42000);
    }

    private function startRequest(
        string $workflowType,
        WorkflowOptions $options,
        array $args = [],
    ): StartWorkflowExecutionRequest {
        $clientOptions = (new \Temporal\Client\ClientOptions())
            ->withNamespace(self::NAMESPACE)
            ->withIdentity(self::IDENTITY);

        $result = null;
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('StartWorkflowExecution')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(static function (StartWorkflowExecutionRequest $request) use (&$result) {
            $result = $request;
            return true;
        }), \JMac\Testing\Matching\Argument::remaining())->returns((new StartWorkflowExecutionResponse())
            ->setRunId(self::WORKFLOW_RUN_ID));

        $starter = new WorkflowStarter(
            serviceClient: $clientMock,
            converter: DataConverter::createDefault(),
            clientOptions: $clientOptions,
            interceptors: Pipeline::prepare([]),
        );

        $execution = $starter->start($workflowType, $options, $args);

        if (self::WORKFLOW_RUN_ID !== $execution->getRunID()) {
            \Testo\Assert::fail('Unexpected workflow run ID.');
        }

        return $result;
    }
}
