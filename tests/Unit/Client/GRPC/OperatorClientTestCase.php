<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\GRPC;

use Temporal\Api\Operatorservice\V1\AddOrUpdateRemoteClusterRequest;
use Temporal\Api\Operatorservice\V1\AddOrUpdateRemoteClusterResponse;
use Temporal\Api\Operatorservice\V1\AddSearchAttributesRequest;
use Temporal\Api\Operatorservice\V1\AddSearchAttributesResponse;
use Temporal\Api\Operatorservice\V1\CreateNexusEndpointRequest;
use Temporal\Api\Operatorservice\V1\CreateNexusEndpointResponse;
use Temporal\Api\Operatorservice\V1\DeleteNamespaceRequest;
use Temporal\Api\Operatorservice\V1\DeleteNamespaceResponse;
use Temporal\Api\Operatorservice\V1\DeleteNexusEndpointRequest;
use Temporal\Api\Operatorservice\V1\DeleteNexusEndpointResponse;
use Temporal\Api\Operatorservice\V1\GetNexusEndpointRequest;
use Temporal\Api\Operatorservice\V1\GetNexusEndpointResponse;
use Temporal\Api\Operatorservice\V1\ListClustersRequest;
use Temporal\Api\Operatorservice\V1\ListClustersResponse;
use Temporal\Api\Operatorservice\V1\ListNexusEndpointsRequest;
use Temporal\Api\Operatorservice\V1\ListNexusEndpointsResponse;
use Temporal\Api\Operatorservice\V1\ListSearchAttributesRequest;
use Temporal\Api\Operatorservice\V1\ListSearchAttributesResponse;
use Temporal\Api\Operatorservice\V1\OperatorServiceClient as ApiOperatorServiceClient;
use Temporal\Api\Operatorservice\V1\RemoveRemoteClusterRequest;
use Temporal\Api\Operatorservice\V1\RemoveRemoteClusterResponse;
use Temporal\Api\Operatorservice\V1\RemoveSearchAttributesRequest;
use Temporal\Api\Operatorservice\V1\RemoveSearchAttributesResponse;
use Temporal\Api\Operatorservice\V1\UpdateNexusEndpointRequest;
use Temporal\Api\Operatorservice\V1\UpdateNexusEndpointResponse;
use Temporal\Client\GRPC\Connection\ConnectionState;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\GrpcClientInterface;
use Temporal\Client\GRPC\OperatorClient;
use Temporal\Client\GRPC\OperatorClientInterface;
use Temporal\Interceptor\GrpcClientInterceptor;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Tests\TestCase;

#[\Testo\Codecov\Covers(OperatorClient::class)]
final class OperatorClientTestCase extends TestCase
{
    #[\Testo\Test]
    public function testDeleteNamespaceUsesSdkOperatorClient(): void
    {
        $captured = new class {
            public ?string $method = null;
            public ?DeleteNamespaceRequest $request = null;
            public ?ContextInterface $context = null;
        };

        $client = (new OperatorClient(static fn() => new class extends ApiOperatorServiceClient {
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
                    $this->captured->request = $arg;
                    $this->captured->context = $ctx;

                    return (new DeleteNamespaceResponse())->setDeletedNamespace('temporal-system-deleted');
                }
            }]),
        )->withAuthKey('test-key');

        $response = $client->DeleteNamespace((new DeleteNamespaceRequest())->setNamespace('test-namespace'));

        \Testo\Assert::same($captured->method, 'DeleteNamespace');
        \Testo\Assert::same($captured->request?->getNamespace(), 'test-namespace');
        \Testo\Assert::same($captured->context?->getMetadata()['Authorization'] ?? null, ['Bearer test-key']);
        \Testo\Assert::same($response->getDeletedNamespace(), 'temporal-system-deleted');
    }

    #[\Testo\Test]
    public function addSearchAttributes(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new AddSearchAttributesResponse(),
        );

        $client->AddSearchAttributes(new AddSearchAttributesRequest());

        \Testo\Assert::same($captured->method, 'AddSearchAttributes');
        \Testo\Assert::instanceOf($captured->arg, AddSearchAttributesRequest::class);
    }

    #[\Testo\Test]
    public function removeSearchAttributes(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new RemoveSearchAttributesResponse(),
        );

        $client->RemoveSearchAttributes(new RemoveSearchAttributesRequest());

        \Testo\Assert::same($captured->method, 'RemoveSearchAttributes');
        \Testo\Assert::instanceOf($captured->arg, RemoveSearchAttributesRequest::class);
    }

    #[\Testo\Test]
    public function listSearchAttributes(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new ListSearchAttributesResponse(),
        );

        $client->ListSearchAttributes(new ListSearchAttributesRequest());

        \Testo\Assert::same($captured->method, 'ListSearchAttributes');
        \Testo\Assert::instanceOf($captured->arg, ListSearchAttributesRequest::class);
    }

    #[\Testo\Test]
    public function addOrUpdateRemoteCluster(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new AddOrUpdateRemoteClusterResponse(),
        );

        $client->AddOrUpdateRemoteCluster(new AddOrUpdateRemoteClusterRequest());

        \Testo\Assert::same($captured->method, 'AddOrUpdateRemoteCluster');
        \Testo\Assert::instanceOf($captured->arg, AddOrUpdateRemoteClusterRequest::class);
    }

    #[\Testo\Test]
    public function removeRemoteCluster(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new RemoveRemoteClusterResponse(),
        );

        $client->RemoveRemoteCluster(new RemoveRemoteClusterRequest());

        \Testo\Assert::same($captured->method, 'RemoveRemoteCluster');
        \Testo\Assert::instanceOf($captured->arg, RemoveRemoteClusterRequest::class);
    }

    #[\Testo\Test]
    public function listClusters(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new ListClustersResponse(),
        );

        $client->ListClusters(new ListClustersRequest());

        \Testo\Assert::same($captured->method, 'ListClusters');
        \Testo\Assert::instanceOf($captured->arg, ListClustersRequest::class);
    }

    #[\Testo\Test]
    public function getNexusEndpoint(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new GetNexusEndpointResponse(),
        );

        $client->GetNexusEndpoint(new GetNexusEndpointRequest());

        \Testo\Assert::same($captured->method, 'GetNexusEndpoint');
        \Testo\Assert::instanceOf($captured->arg, GetNexusEndpointRequest::class);
    }

    #[\Testo\Test]
    public function createNexusEndpoint(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new CreateNexusEndpointResponse(),
        );

        $client->CreateNexusEndpoint(new CreateNexusEndpointRequest());

        \Testo\Assert::same($captured->method, 'CreateNexusEndpoint');
        \Testo\Assert::instanceOf($captured->arg, CreateNexusEndpointRequest::class);
    }

    #[\Testo\Test]
    public function updateNexusEndpoint(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new UpdateNexusEndpointResponse(),
        );

        $client->UpdateNexusEndpoint(new UpdateNexusEndpointRequest());

        \Testo\Assert::same($captured->method, 'UpdateNexusEndpoint');
        \Testo\Assert::instanceOf($captured->arg, UpdateNexusEndpointRequest::class);
    }

    #[\Testo\Test]
    public function deleteNexusEndpoint(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new DeleteNexusEndpointResponse(),
        );

        $client->DeleteNexusEndpoint(new DeleteNexusEndpointRequest());

        \Testo\Assert::same($captured->method, 'DeleteNexusEndpoint');
        \Testo\Assert::instanceOf($captured->arg, DeleteNexusEndpointRequest::class);
    }

    #[\Testo\Test]
    public function listNexusEndpoints(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new ListNexusEndpointsResponse(),
        );

        $client->ListNexusEndpoints(new ListNexusEndpointsRequest());

        \Testo\Assert::same($captured->method, 'ListNexusEndpoints');
        \Testo\Assert::instanceOf($captured->arg, ListNexusEndpointsRequest::class);
    }

    #[\Testo\Test]
    public function customContextIsPassedToInterceptor(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new ListClustersResponse(),
        );

        $ctx = $client->getContext()->withMetadata(['x-custom' => ['value']]);
        $client->ListClusters(new ListClustersRequest(), $ctx);

        \Testo\Assert::same($captured->ctx->getMetadata()['x-custom'] ?? null, ['value']);
    }

    #[\Testo\Test]
    public function authKeyIsInjectedIntoContext(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new ListClustersResponse(),
        );

        $client = $client->withAuthKey('operator-key');
        $client->ListClusters(new ListClustersRequest());

        \Testo\Assert::same($captured->ctx->getMetadata()['Authorization'] ?? null, ['Bearer operator-key']);
    }

    #[\Testo\Test]
    public function withoutAuthKeyNoAuthorizationHeader(): void
    {
        [$captured, $client] = $this->createInterceptedClient(
            static fn() => new ListClustersResponse(),
        );

        $client->ListClusters(new ListClustersRequest());

        \Testo\Assert::array($captured->ctx->getMetadata())->doesNotHaveKeys('Authorization');
    }

    #[\Testo\Test]
    public function withContextReturnsNewImmutableInstance(): void
    {
        [, $client] = $this->createInterceptedClient(
            static fn() => new ListClustersResponse(),
        );

        $ctx = $client->getContext()->withMetadata(['foo' => ['bar']]);
        $client2 = $client->withContext($ctx);

        \Testo\Assert::notSame($client2, $client);
        \Testo\Assert::same($client2->getContext(), $ctx);
        \Testo\Assert::notSame($client->getContext(), $ctx);
    }

    #[\Testo\Test]
    public function withAuthKeyReturnsNewImmutableInstance(): void
    {
        [, $client] = $this->createInterceptedClient(
            static fn() => new ListClustersResponse(),
        );

        $client2 = $client->withAuthKey('key');

        \Testo\Assert::notSame($client2, $client);
    }

    #[\Testo\Test]
    public function closeDisconnectsConnection(): void
    {
        $client = (new OperatorClient(static fn() => new class extends ApiOperatorServiceClient {
            public function __construct() {}

            public function getConnectivityState($try_to_connect = false): int
            {
                return ConnectionState::TransientFailure->value;
            }

            public function close(): void {}
        }));

        $client->close();

        \Testo\Assert::false($client->getConnection()->isConnected());
    }

    #[\Testo\Test]
    public function implementsGrpcClientInterface(): void
    {
        [, $client] = $this->createInterceptedClient(
            static fn() => new ListClustersResponse(),
        );

        \Testo\Assert::instanceOf($client, GrpcClientInterface::class);
    }

    #[\Testo\Test]
    public function implementsOperatorClientInterface(): void
    {
        [, $client] = $this->createInterceptedClient(
            static fn() => new ListClustersResponse(),
        );

        \Testo\Assert::instanceOf($client, OperatorClientInterface::class);
    }

    /**
     * @return array{object, OperatorClient}
     */
    private function createInterceptedClient(\Closure $responseFactory): array
    {
        $captured = new class {
            public ?string $method = null;
            public ?object $arg = null;
            public ?ContextInterface $ctx = null;
        };

        $client = (new OperatorClient(static fn() => new class extends ApiOperatorServiceClient {
            public function __construct() {}

            public function getConnectivityState($try_to_connect = false): int
            {
                return ConnectionState::Ready->value;
            }

            public function close(): void {}
        }))->withInterceptorPipeline(
            Pipeline::prepare([new class($captured, $responseFactory) implements GrpcClientInterceptor {
                public function __construct(
                    private readonly object $captured,
                    private readonly \Closure $responseFactory,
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

                    return ($this->responseFactory)();
                }
            }]),
        );

        return [$captured, $client];
    }
}
