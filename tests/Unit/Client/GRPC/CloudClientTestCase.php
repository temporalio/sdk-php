<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\GRPC;

use Temporal\Api\Cloud\Cloudservice\V1\CloudServiceClient as ApiCloudServiceClient;
use Temporal\Api\Cloud\Cloudservice\V1\GetUsersRequest;
use Temporal\Api\Cloud\Cloudservice\V1\GetUsersResponse;
use Temporal\Client\GRPC\CloudClient;
use Temporal\Client\GRPC\CloudClientInterface;
use Temporal\Client\GRPC\Connection\ConnectionState;
use Temporal\Client\GRPC\Context;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\GrpcClientInterface;
use Temporal\Interceptor\GrpcClientInterceptor;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Tests\TestCase;

#[\Testo\Codecov\Covers(CloudClient::class)]
final class CloudClientTestCase extends TestCase
{
    #[\Testo\Test]
    public function rpcIsDispatchedByMethodName(): void
    {
        [$captured, $client] = $this->createInterceptedClient();

        $response = $client->GetUsers((new GetUsersRequest())->setPageSize(10));

        \Testo\Assert::same($captured->method, 'GetUsers');
        \Testo\Assert::instanceOf($captured->arg, GetUsersRequest::class);
        \Testo\Assert::same($captured->arg->getPageSize(), 10);
        \Testo\Assert::same($response->getNextPageToken(), 'next-page');
    }

    #[\Testo\Test]
    public function apiVersionIsInjectedIntoContext(): void
    {
        [$captured, $client] = $this->createInterceptedClient();

        $client->withApiVersion('2024-05-13-00')->GetUsers(new GetUsersRequest());

        \Testo\Assert::same($captured->ctx->getMetadata()['temporal-cloud-api-version'] ?? null, ['2024-05-13-00']);
    }

    #[\Testo\Test]
    public function withoutApiVersionNoVersionHeader(): void
    {
        [$captured, $client] = $this->createInterceptedClient();

        $client->GetUsers(new GetUsersRequest());

        \Testo\Assert::array($captured->ctx->getMetadata())->doesNotHaveKeys('temporal-cloud-api-version');
    }

    #[\Testo\Test]
    public function apiVersionIsInjectedIntoPerCallContext(): void
    {
        [$captured, $client] = $this->createInterceptedClient();

        $client->withApiVersion('2024-05-13-00')->GetUsers(new GetUsersRequest(), Context::default()->withTimeout(5));

        \Testo\Assert::same($captured->ctx->getMetadata()['temporal-cloud-api-version'] ?? null, ['2024-05-13-00']);
    }

    #[\Testo\Test]
    public function apiVersionDoesNotOverrideExplicitContextHeader(): void
    {
        [$captured, $client] = $this->createInterceptedClient();

        $client
            ->withContext($client->getContext()->withMetadata(['temporal-cloud-api-version' => ['explicit']]))
            ->withApiVersion('2024-05-13-00')
            ->GetUsers(new GetUsersRequest());

        \Testo\Assert::same($captured->ctx->getMetadata()['temporal-cloud-api-version'] ?? null, ['explicit']);
    }

    #[\Testo\Test]
    public function apiVersionDoesNotOverrideExplicitPerCallHeader(): void
    {
        [$captured, $client] = $this->createInterceptedClient();

        $ctx = Context::default()->withMetadata(['temporal-cloud-api-version' => ['explicit']]);
        $client->withApiVersion('2024-05-13-00')->GetUsers(new GetUsersRequest(), $ctx);

        \Testo\Assert::same($captured->ctx->getMetadata()['temporal-cloud-api-version'] ?? null, ['explicit']);
    }

    #[\Testo\Test]
    public function apiVersionIsCombinedWithAuthKey(): void
    {
        [$captured, $client] = $this->createInterceptedClient();

        $client->withApiVersion('2024-05-13-00')->withAuthKey('cloud-key')->GetUsers(new GetUsersRequest());

        \Testo\Assert::same($captured->ctx->getMetadata()['temporal-cloud-api-version'] ?? null, ['2024-05-13-00']);
        \Testo\Assert::same($captured->ctx->getMetadata()['Authorization'] ?? null, ['Bearer cloud-key']);
    }

    #[\Testo\Test]
    public function withApiVersionReturnsNewImmutableInstance(): void
    {
        [$captured, $client] = $this->createInterceptedClient();

        $client2 = $client->withApiVersion('2024-05-13-00');
        $client->GetUsers(new GetUsersRequest());

        \Testo\Assert::notSame($client2, $client);
        \Testo\Assert::array($captured->ctx->getMetadata())->doesNotHaveKeys('temporal-cloud-api-version');
    }

    #[\Testo\Test]
    public function implementsCloudClientInterface(): void
    {
        [, $client] = $this->createInterceptedClient();

        \Testo\Assert::instanceOf($client, CloudClientInterface::class);
        \Testo\Assert::instanceOf($client, GrpcClientInterface::class);
    }

    /**
     * @return array{object, CloudClient}
     */
    private function createInterceptedClient(): array
    {
        $captured = new class {
            public ?string $method = null;
            public ?object $arg = null;
            public ?ContextInterface $ctx = null;
        };

        $client = (new CloudClient(static fn() => new class extends ApiCloudServiceClient {
            public function __construct() {}

            public function getConnectivityState($try_to_connect = false): int
            {
                return ConnectionState::Ready->value;
            }

            public function close(): void {}
        }))->withInterceptorPipeline(
            Pipeline::prepare([new class($captured) implements GrpcClientInterceptor {
                public function __construct(
                    private readonly object $captured,
                ) {}

                public function interceptCall(
                    string $method,
                    object $arg,
                    ContextInterface $ctx,
                    callable $next,
                ): object {
                    $this->captured->method = $method;
                    $this->captured->arg = $arg;
                    $this->captured->ctx = $ctx;

                    return (new GetUsersResponse())->setNextPageToken('next-page');
                }
            }]),
        );

        return [$captured, $client];
    }
}
