<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Testing;

use Google\Protobuf\GPBEmpty;
use Grpc\UnaryCall;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Common\V1\WorkflowExecution;
use Temporal\Api\Testservice\V1\TestServiceClient;
use Temporal\Api\Update\V1\Outcome;
use Temporal\Api\Update\V1\UpdateRef;
use Temporal\Api\Workflowservice\V1\PollWorkflowExecutionUpdateResponse;
use Temporal\Api\Workflowservice\V1\UpdateWorkflowExecutionResponse;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\ServiceClient;
use Temporal\Client\Update\LifecycleStage;
use Temporal\Client\WorkflowClient;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Client\TimeoutException;
use Temporal\Exception\Client\WorkflowUpdateRPCTimeoutOrCanceledException;
use Temporal\Interceptor\GrpcClientInterceptor;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Testing\TestService;
use Temporal\Testing\TimeLockingInterceptor;

final class TimeLockingInterceptorTestCase extends TestCase
{
    public static function waits(): iterable
    {
        yield 'handle result' => [false, false];
        yield 'completed update' => [true, false];
        yield 'handle timeout' => [false, true];
        yield 'completed update timeout' => [true, true];
    }

    #[DataProvider('waits')]
    public function testUpdateWaitUnlocksTimeSkipping(bool $completed, bool $timeout): void
    {
        $call = $this->createMock(UnaryCall::class);
        $call->method('wait')->willReturn([new GPBEmpty(), (object) ['code' => 0]]);
        $testClient = $this->createMock(TestServiceClient::class);
        $testClient->method('LockTimeSkipping')->willReturn($call);
        $testClient->method('UnlockTimeSkipping')->willReturn($call);
        $testService = new TestService($testClient);
        $testService->lockTimeSkipping();
        $waitLocks = [];
        $elapsed = 0;
        $server = $this->createMock(GrpcClientInterceptor::class);
        $server->method('interceptCall')->willReturnCallback(
            static function (string $method, object $arg, ContextInterface $ctx) use (
                $testService,
                $timeout,
                &$waitLocks,
                &$elapsed,
            ): object {
                $response = $method === 'UpdateWorkflowExecution'
                    ? (new UpdateWorkflowExecutionResponse())->setUpdateRef(
                        (new UpdateRef())->setUpdateId('update-id')->setWorkflowExecution(
                            new WorkflowExecution(['workflow_id' => 'workflow-id']),
                        ),
                    )
                    : new PollWorkflowExecutionUpdateResponse();
                if ($arg->getWaitPolicy()->getLifecycleStage() !== LifecycleStage::StageCompleted->value) {
                    self::assertSame(1, $testService->lockDelta());
                    return $response;
                }

                $waitLocks[] = $testService->lockDelta();
                if ($timeout || $testService->lockDelta() !== 0) {
                    throw new TimeoutException(previous: new \RuntimeException(
                        'The update timer did not complete before the deadline.',
                    ));
                }

                $elapsed += 86400;
                return $response->setOutcome(
                    (new Outcome())->setSuccess(
                        EncodedValues::fromValues(['timer complete'], DataConverter::createDefault())->toPayloads(),
                    ),
                );
            },
        );
        $provider = new SimplePipelineProvider([new TimeLockingInterceptor($testService), $server]);
        $service = ServiceClient::create('127.0.0.1:1')->withInterceptorPipeline(
            $provider->getPipeline(GrpcClientInterceptor::class),
        );
        $client = new WorkflowClient($service, interceptorProvider: $provider);
        $stub = $client->newUntypedRunningWorkflowStub('workflow-id');

        try {
            if ($completed) {
                $result = $stub->update('timer')->getValue(0);
            } else {
                $handle = $stub->startUpdate('timer');
                self::assertSame(1, $testService->lockDelta());
                $result = $handle->getResult(5);
                self::assertSame($result, $handle->getResult(5));
            }
            self::assertFalse($timeout);
            self::assertSame('timer complete', $result);
            self::assertSame(86400, $elapsed);
        } catch (WorkflowUpdateRPCTimeoutOrCanceledException $e) {
            if (!$timeout) {
                throw $e;
            }
            self::assertSame('The update timer did not complete before the deadline.', $e->getPrevious()->getMessage());
        } finally {
            self::assertSame(1, $testService->lockDelta());
        }

        self::assertSame([0], $waitLocks);
    }
}
