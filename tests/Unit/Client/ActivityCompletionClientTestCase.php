<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Workflowservice\V1\RecordActivityTaskHeartbeatByIdRequest;
use Temporal\Api\Workflowservice\V1\RecordActivityTaskHeartbeatByIdResponse;
use Temporal\Api\Workflowservice\V1\RecordActivityTaskHeartbeatRequest;
use Temporal\Api\Workflowservice\V1\RecordActivityTaskHeartbeatResponse;
use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\Client\ActivityPausedException;
use Temporal\Exception\Client\ActivityResetException;
use Temporal\Internal\Client\ActivityCompletionClient;

#[CoversClass(ActivityCompletionClient::class)]
final class ActivityCompletionClientTestCase extends TestCase
{
    /**
     * @return iterable<string, array{bool, bool, bool, class-string|null}>
     */
    public static function provideHeartbeatResponses(): iterable
    {
        yield 'running' => [false, false, false, null];
        yield 'cancel requested' => [true, false, false, ActivityCanceledException::class];
        yield 'paused' => [false, true, false, ActivityPausedException::class];
        yield 'reset' => [false, false, true, ActivityResetException::class];
        yield 'cancel requested and paused' => [true, true, false, ActivityCanceledException::class];
        yield 'cancel requested and reset' => [true, false, true, ActivityCanceledException::class];
        yield 'paused and reset' => [false, true, true, ActivityPausedException::class];
        yield 'cancel requested, paused and reset' => [true, true, true, ActivityCanceledException::class];
    }

    #[DataProvider('provideHeartbeatResponses')]
    public function testRecordHeartbeatById(
        bool $cancelRequested,
        bool $paused,
        bool $reset,
        ?string $expectedException,
    ): void {
        $request = null;
        $client = $this->createMock(ServiceClientInterface::class);
        $client->expects($this->once())
            ->method('RecordActivityTaskHeartbeatById')
            ->willReturnCallback(
                static function (RecordActivityTaskHeartbeatByIdRequest $r) use (
                    &$request,
                    $cancelRequested,
                    $paused,
                    $reset,
                ): RecordActivityTaskHeartbeatByIdResponse {
                    $request = $r;

                    return (new RecordActivityTaskHeartbeatByIdResponse())
                        ->setCancelRequested($cancelRequested)
                        ->setActivityPaused($paused)
                        ->setActivityReset($reset);
                },
            );

        if ($expectedException !== null) {
            $this->expectException($expectedException);
        }

        $this->completionClient($client)->recordHeartbeat('workflow-id', 'run-id', 'activity-id', 'details');

        self::assertSame('workflow-id', $request->getWorkflowId());
        self::assertSame('run-id', $request->getRunId());
        self::assertSame('activity-id', $request->getActivityId());
        self::assertSame(['details'], $this->decodeDetails($request->getDetails()));
    }

    #[DataProvider('provideHeartbeatResponses')]
    public function testRecordHeartbeatByToken(
        bool $cancelRequested,
        bool $paused,
        bool $reset,
        ?string $expectedException,
    ): void {
        $request = null;
        $client = $this->createMock(ServiceClientInterface::class);
        $client->expects($this->once())
            ->method('RecordActivityTaskHeartbeat')
            ->willReturnCallback(
                static function (RecordActivityTaskHeartbeatRequest $r) use (
                    &$request,
                    $cancelRequested,
                    $paused,
                    $reset,
                ): RecordActivityTaskHeartbeatResponse {
                    $request = $r;

                    return (new RecordActivityTaskHeartbeatResponse())
                        ->setCancelRequested($cancelRequested)
                        ->setActivityPaused($paused)
                        ->setActivityReset($reset);
                },
            );

        if ($expectedException !== null) {
            $this->expectException($expectedException);
        }

        $this->completionClient($client)->recordHeartbeatByToken('task-token', 'details');

        self::assertSame('task-token', $request->getTaskToken());
        self::assertSame(['details'], $this->decodeDetails($request->getDetails()));
    }

    private function completionClient(ServiceClientInterface $client): ActivityCompletionClient
    {
        return new ActivityCompletionClient($client, new ClientOptions(), DataConverter::createDefault());
    }

    /**
     * @return array<array-key, mixed>
     */
    private function decodeDetails(?\Temporal\Api\Common\V1\Payloads $details): array
    {
        self::assertNotNull($details);

        return EncodedValues::fromPayloads($details, DataConverter::createDefault())->getValues();
    }
}
