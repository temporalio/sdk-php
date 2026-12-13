<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\GRPC;

use Grpc\BaseStub;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Cloud\Cloudservice\V1\GetUsersRequest;
use Temporal\Api\Operatorservice\V1\ListSearchAttributesRequest;
use Temporal\Api\Workflowservice\V1\GetSystemInfoRequest;
use Temporal\Client\ActivityClient;
use Temporal\Client\GRPC\CloudClient;
use Temporal\Client\GRPC\Connection\ConnectionState;
use Temporal\Client\GRPC\OperatorClient;
use Temporal\Client\GRPC\ServiceClient;
use Temporal\Client\ScheduleClient;
use Temporal\Client\WorkflowClient;
use Temporal\Common\EnvConfig\Client\ConfigProfile;
use Temporal\Common\SdkVersion;

final class SdkIdentityHeadersTestCase extends TestCase
{
    private const WORKFLOW_SERVICE = 'Temporal\Api\Workflowservice\V1';
    private const OPERATOR_SERVICE = 'Temporal\Api\Operatorservice\V1';
    private const CLOUD_SERVICE = 'Temporal\Api\Cloud\Cloudservice\V1';

    public static function provideClientCalls(): iterable
    {
        yield 'service client' => [
            self::WORKFLOW_SERVICE,
            static fn(\Closure $stub) => (new ServiceClient($stub))->GetSystemInfo(new GetSystemInfoRequest()),
        ];
        yield 'service client with an API key' => [
            self::WORKFLOW_SERVICE,
            static fn(\Closure $stub) => (new ServiceClient($stub))
                ->withAuthKey('test-key')
                ->GetSystemInfo(new GetSystemInfoRequest()),
        ];
        yield 'service client with a timeout' => [
            self::WORKFLOW_SERVICE,
            static function (\Closure $stub): void {
                $client = new ServiceClient($stub);
                $client->withContext($client->getContext()->withTimeout(5))->GetSystemInfo(new GetSystemInfoRequest());
            },
        ];
        yield 'workflow client' => [
            self::WORKFLOW_SERVICE,
            static fn(\Closure $stub) => WorkflowClient::create(new ServiceClient($stub))
                ->getServiceClient()
                ->GetSystemInfo(new GetSystemInfoRequest()),
        ];
        yield 'schedule client' => [
            self::WORKFLOW_SERVICE,
            static fn(\Closure $stub) => ScheduleClient::create(new ServiceClient($stub))->listSchedules(),
        ];
        yield 'activity client' => [
            self::WORKFLOW_SERVICE,
            static fn(\Closure $stub) => ActivityClient::create(new ServiceClient($stub))->countExecutions(''),
        ];
        yield 'operator client' => [
            self::OPERATOR_SERVICE,
            static fn(\Closure $stub) => (new OperatorClient($stub))->ListSearchAttributes(new ListSearchAttributesRequest()),
        ];
        yield 'cloud client' => [
            self::CLOUD_SERVICE,
            static fn(\Closure $stub) => (new CloudClient($stub))
                ->withApiVersion('2025-01-01')
                ->withAuthKey('test-key')
                ->GetUsers(new GetUsersRequest()),
        ];
    }

    #[DataProvider('provideClientCalls')]
    public function testEveryCallSendsPhpSdkIdentity(string $service, \Closure $call): void
    {
        $stub = new MetadataCapturingStub($service);

        $call(static fn(): BaseStub => $stub);

        self::assertNotSame([], $stub->metadata);
        foreach ($stub->metadata as $metadata) {
            self::assertSame([SdkVersion::SDK_NAME], $metadata['client-name']);
            self::assertSame([SdkVersion::getSdkVersion()], $metadata['client-version']);
        }
    }

    public function testEnvConfigClientSendsPhpSdkIdentity(): void
    {
        $profile = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'default',
            apiKey: null,
            grpcMeta: ['x-custom' => 'value'],
        );

        $metadata = $profile->toServiceClient()->getContext()->getMetadata();

        self::assertSame([SdkVersion::SDK_NAME], $metadata['client-name']);
        self::assertSame([SdkVersion::getSdkVersion()], $metadata['client-version']);
    }
}

final class MetadataCapturingStub extends BaseStub
{
    /** @var list<array<string, list<string>>> */
    public array $metadata = [];

    public function __construct(
        private readonly string $service,
    ) {}

    public function __call(string $method, array $args): object
    {
        $this->metadata[] = $args[1];
        $response = $this->service . '\\' . $method . 'Response';

        return new class(new $response()) {
            public function __construct(
                private readonly object $response,
            ) {}

            public function wait(): array
            {
                return [$this->response, (object) ['code' => 0]];
            }
        };
    }

    public function getConnectivityState($try_to_connect = false): int
    {
        return ConnectionState::Ready->value;
    }

    public function close(): void {}
}
