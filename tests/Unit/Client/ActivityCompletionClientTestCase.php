<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use Temporal\Api\Workflowservice\V1\RecordActivityTaskHeartbeatByIdResponse;
use Temporal\Api\Workflowservice\V1\RecordActivityTaskHeartbeatResponse;
use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\GRPC\StatusCode;
use Temporal\DataConverter\DataConverter;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\Client\ActivityCompletionFailureException;
use Temporal\Exception\Client\ActivityNotExistsException;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Internal\Client\ActivityCompletionClient;
use Temporal\Tests\TestCase;

#[CoversClass(ActivityCompletionClient::class)]
final class ActivityCompletionClientTestCase extends TestCase
{
    public static function serviceFailures(): iterable
    {
        foreach ([false, true] as $byToken) {
            foreach ([StatusCode::PERMISSION_DENIED, StatusCode::UNAUTHENTICATED, StatusCode::UNAVAILABLE] as $code) {
                yield ($byToken ? 'token' : 'id') . '-' . $code => [$byToken, $code];
            }
        }
    }

    public static function cancellationMethods(): iterable
    {
        yield 'id' => [false];
        yield 'token' => [true];
    }

    public static function completionMethods(): iterable
    {
        $byId = ['workflow-id', 'run-id', 'activity-id'];
        $failure = new \RuntimeException('Activity failed');

        yield 'complete' => ['complete', $byId, 'RespondActivityTaskCompletedById', 'activity-id'];
        yield 'completeByToken' => ['completeByToken', ['task-token'], 'RespondActivityTaskCompleted', null];
        yield 'completeExceptionally' => ['completeExceptionally', [...$byId, $failure], 'RespondActivityTaskFailedById', 'activity-id'];
        yield 'completeExceptionallyByToken' => ['completeExceptionallyByToken', ['task-token', $failure], 'RespondActivityTaskFailed', null];
        yield 'recordHeartbeat' => ['recordHeartbeat', $byId, 'RecordActivityTaskHeartbeatById', 'activity-id'];
        yield 'recordHeartbeatByToken' => ['recordHeartbeatByToken', ['task-token'], 'RecordActivityTaskHeartbeat', null];
    }

    #[DataProvider('serviceFailures')]
    public function testReportCancellationThrowsServiceFailure(bool $byToken, int $code): void
    {
        $error = new ServiceClientException((object) [
            'code' => $code,
            'details' => 'Cancellation report failed',
            'metadata' => [],
        ]);
        $client = $this->clientWithFailure($byToken ? 'RespondActivityTaskCanceled' : 'RespondActivityTaskCanceledById', $error);

        $this->expectException(ActivityCompletionFailureException::class);

        try {
            if ($byToken) {
                $client->reportCancellationByToken('task-token');
            } else {
                $client->reportCancellation('workflow-id', 'run-id', 'activity-id');
            }
        } catch (ActivityCompletionFailureException $e) {
            self::assertSame($error, $e->getPrevious());
            self::assertSame($code, $e->getCode());
            self::assertSame($byToken ? null : 'activity-id', $e->getActivityId());
            self::assertSame($byToken ? $error->getMessage() : '', $e->getMessage());

            throw $e;
        }
    }

    #[DataProvider('cancellationMethods')]
    public function testReportCancellationIgnoresNotFound(bool $byToken): void
    {
        $error = new ServiceClientException((object) [
            'code' => StatusCode::NOT_FOUND,
            'details' => 'Activity not found',
            'metadata' => [],
        ]);
        $client = $this->clientWithFailure($byToken ? 'RespondActivityTaskCanceled' : 'RespondActivityTaskCanceledById', $error);

        if ($byToken) {
            $client->reportCancellationByToken('task-token');
        } else {
            $client->reportCancellation('workflow-id', 'run-id', 'activity-id');
        }
    }

    #[DataProvider('completionMethods')]
    public function testNotFoundThrowsActivityNotExists(string $method, array $arguments, string $rpc, ?string $activityId): void
    {
        $error = new ServiceClientException((object) ['code' => StatusCode::NOT_FOUND]);
        $client = $this->clientWithFailure($rpc, $error);

        try {
            $client->{$method}(...$arguments);
            self::fail('The client did not throw an exception.');
        } catch (ActivityNotExistsException $e) {
            self::assertSame($error, $e->getPrevious());
            self::assertSame(StatusCode::NOT_FOUND, $e->getCode());
            self::assertSame($activityId, $e->getActivityId());
        }
    }

    #[DataProvider('completionMethods')]
    public function testOtherErrorThrowsCompletionFailure(string $method, array $arguments, string $rpc, ?string $activityId): void
    {
        $error = new ServiceClientException((object) ['code' => StatusCode::PERMISSION_DENIED]);
        $client = $this->clientWithFailure($rpc, $error);

        try {
            $client->{$method}(...$arguments);
            self::fail('The client did not throw an exception.');
        } catch (ActivityCompletionFailureException $e) {
            self::assertSame($error, $e->getPrevious());
            self::assertSame(StatusCode::PERMISSION_DENIED, $e->getCode());
            self::assertSame($activityId, $e->getActivityId());
        }
    }

    public function testHeartbeatThrowsWhenServerRequestsCancellation(): void
    {
        $service = $this->createMock(ServiceClientInterface::class);
        $service->method('RecordActivityTaskHeartbeatById')
            ->willReturn((new RecordActivityTaskHeartbeatByIdResponse())->setCancelRequested(true));
        $client = new ActivityCompletionClient($service, new ClientOptions(), DataConverter::createDefault());

        $this->expectException(ActivityCanceledException::class);

        $client->recordHeartbeat('workflow-id', 'run-id', 'activity-id');
    }

    public function testHeartbeatByTokenThrowsWhenServerRequestsCancellation(): void
    {
        $service = $this->createMock(ServiceClientInterface::class);
        $service->method('RecordActivityTaskHeartbeat')
            ->willReturn((new RecordActivityTaskHeartbeatResponse())->setCancelRequested(true));
        $client = new ActivityCompletionClient($service, new ClientOptions(), DataConverter::createDefault());

        $this->expectException(ActivityCanceledException::class);

        $client->recordHeartbeatByToken('task-token');
    }

    private function clientWithFailure(string $rpc, ServiceClientException $error): ActivityCompletionClient
    {
        $service = $this->createMock(ServiceClientInterface::class);
        $service->expects(self::once())
            ->method($rpc)
            ->willThrowException($error);

        return new ActivityCompletionClient($service, new ClientOptions(), DataConverter::createDefault());
    }
}
