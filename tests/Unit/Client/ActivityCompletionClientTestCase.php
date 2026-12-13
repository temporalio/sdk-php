<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\GRPC\StatusCode;
use Temporal\DataConverter\DataConverter;
use Temporal\Exception\Client\ActivityCompletionFailureException;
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

    #[DataProvider('serviceFailures')]
    public function testReportCancellationThrowsServiceFailure(bool $byToken, int $code): void
    {
        $error = new ServiceClientException((object) [
            'code' => $code,
            'details' => 'Cancellation report failed',
            'metadata' => [],
        ]);
        $client = $this->clientWithFailure($byToken, $error);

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
        $client = $this->clientWithFailure($byToken, $error);

        if ($byToken) {
            $client->reportCancellationByToken('task-token');
        } else {
            $client->reportCancellation('workflow-id', 'run-id', 'activity-id');
        }
    }

    private function clientWithFailure(bool $byToken, ServiceClientException $error): ActivityCompletionClient
    {
        $service = $this->createMock(ServiceClientInterface::class);
        $service->expects(self::once())
            ->method($byToken ? 'RespondActivityTaskCanceled' : 'RespondActivityTaskCanceledById')
            ->willThrowException($error);

        return new ActivityCompletionClient($service, new ClientOptions(), DataConverter::createDefault());
    }
}
