<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\Headers;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Nexus;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHttpClient;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class HeadersTest extends TestCase
{
    #[Test]
    public function customHeadersArePropagated(
        State $state,
        NexusEndpoints $endpoints,
        NexusHttpClient $http,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'test-nexus-hdr');

        [$code, $resp, ] = $http->post(
            $endpoint,
            'HeaderEchoService',
            'echoHeader',
            'X-Custom-Header',
            ['X-Custom-Header' => 'my-test-value'],
        );

        self::assertSame(200, $code, $resp);
        self::assertSame('my-test-value', \json_decode($resp));
    }
}

#[Service(name: 'HeaderEchoService')]
interface HeaderEchoService
{
    #[Operation]
    public function echoHeader(string $headerName): string;
}

#[ServiceHandler(HeaderEchoService::class)]
class HeaderEchoServiceHandler
{
    public function echoHeader(string $headerName): string
    {
        return Nexus::getCurrentOperationContext()->headers->get($headerName) ?? "missing:{$headerName}";
    }
}
