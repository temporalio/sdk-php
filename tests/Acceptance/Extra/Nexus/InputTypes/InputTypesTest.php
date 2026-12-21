<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\InputTypes;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHttpClient;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class InputTypesTest extends TestCase
{
    #[Test]
    public function voidScalarAndDtoValuesRoundTrip(
        State $state,
        NexusEndpoints $endpoints,
        NexusHttpClient $http,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-input-types');

        [$code, $resp, ] = $http->post($endpoint, 'ShapeService', 'pingNoInput', null);
        self::assertSame(200, $code, $resp);
        self::assertSame('pong', \json_decode($resp));

        [$code, $resp, ] = $http->post($endpoint, 'ShapeService', 'doubleInt', 21);
        self::assertSame(200, $code, $resp);
        self::assertSame(42, \json_decode($resp));

        [$code, $resp, ] = $http->post($endpoint, 'ShapeService', 'echoDto', ['name' => 'Ada', 'value' => 99]);
        self::assertSame(200, $code, $resp);
        self::assertSame(['name' => 'Ada', 'value' => 99], \json_decode($resp, true));
    }
}

final class Item
{
    public function __construct(
        public string $name = '',
        public int $value = 0,
    ) {}
}

#[Service(name: 'ShapeService')]
interface ShapeService
{
    #[Operation]
    public function pingNoInput(): string;

    #[Operation]
    public function doubleInt(int $x): int;

    #[Operation]
    public function echoDto(Item $item): Item;
}

#[ServiceHandler(ShapeService::class)]
class ShapeServiceHandler
{
    public function pingNoInput(): string
    {
        return 'pong';
    }

    public function doubleInt(int $x): int
    {
        return $x * 2;
    }

    public function echoDto(Item $item): Item
    {
        return new Item($item->name, $item->value);
    }
}
