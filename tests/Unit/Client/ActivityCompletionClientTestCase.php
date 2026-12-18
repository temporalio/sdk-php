<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use Temporal\Api\Common\V1\Payloads;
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
use Temporal\Tests\TestCase;

#[CoversClass(ActivityCompletionClient::class)]
final class ActivityCompletionClientTestCase extends TestCase
{
    public static function provideHeartbeatExceptions(): iterable
    {
        yield 'cancel' => [['cancel_requested' => true], ActivityCanceledException::class];
        yield 'pause' => [['activity_paused' => true], ActivityPausedException::class];
        yield 'reset' => [['activity_reset' => true], ActivityResetException::class];
        yield 'cancel takes priority over pause and reset' => [
            ['cancel_requested' => true, 'activity_paused' => true, 'activity_reset' => true],
            ActivityCanceledException::class,
        ];
        yield 'pause takes priority over reset' => [
            ['activity_paused' => true, 'activity_reset' => true],
            ActivityPausedException::class,
        ];
    }

    public function testRecordHeartbeatSendsRequestById(): void
    {
        $client = $this->createMock(ServiceClientInterface::class);
        $client->expects($this->once())
            ->method('RecordActivityTaskHeartbeatById')
            ->willReturnCallback(static function (RecordActivityTaskHeartbeatByIdRequest $request) {
                self::assertSame('namespace', $request->getNamespace());
                self::assertSame('identity', $request->getIdentity());
                self::assertSame('workflow-id', $request->getWorkflowId());
                self::assertSame('run-id', $request->getRunId());
                self::assertSame('activity-id', $request->getActivityId());
                self::assertSame(['details'], self::decodeDetails($request->getDetails()));

                return new RecordActivityTaskHeartbeatByIdResponse();
            });

        $this->completionClient($client)->recordHeartbeat('workflow-id', 'run-id', 'activity-id', 'details');
    }

    public function testRecordHeartbeatByTokenSendsRequest(): void
    {
        $client = $this->createMock(ServiceClientInterface::class);
        $client->expects($this->once())
            ->method('RecordActivityTaskHeartbeat')
            ->willReturnCallback(static function (RecordActivityTaskHeartbeatRequest $request) {
                self::assertSame('namespace', $request->getNamespace());
                self::assertSame('identity', $request->getIdentity());
                self::assertSame('task-token', $request->getTaskToken());
                self::assertSame(['details'], self::decodeDetails($request->getDetails()));

                return new RecordActivityTaskHeartbeatResponse();
            });

        $this->completionClient($client)->recordHeartbeatByToken('task-token', 'details');
    }

    #[DataProvider('provideHeartbeatExceptions')]
    public function testRecordHeartbeatThrowsForResponseFlags(array $flags, string $expected): void
    {
        $client = $this->createStub(ServiceClientInterface::class);
        $client->method('RecordActivityTaskHeartbeatById')
            ->willReturn(new RecordActivityTaskHeartbeatByIdResponse($flags));

        $completion = $this->completionClient($client);
        $this->expectException($expected);
        $completion->recordHeartbeat('workflow-id', 'run-id', 'activity-id');
    }

    #[DataProvider('provideHeartbeatExceptions')]
    public function testRecordHeartbeatByTokenThrowsForResponseFlags(array $flags, string $expected): void
    {
        $client = $this->createStub(ServiceClientInterface::class);
        $client->method('RecordActivityTaskHeartbeat')
            ->willReturn(new RecordActivityTaskHeartbeatResponse($flags));

        $completion = $this->completionClient($client);
        $this->expectException($expected);
        $completion->recordHeartbeatByToken('task-token');
    }

    private function completionClient(ServiceClientInterface $client): ActivityCompletionClient
    {
        $options = (new ClientOptions())->withNamespace('namespace')->withIdentity('identity');

        return new ActivityCompletionClient($client, $options, DataConverter::createDefault());
    }

    private static function decodeDetails(Payloads $details): array
    {
        return EncodedValues::fromPayloads($details, DataConverter::createDefault())->getValues();
    }
}
