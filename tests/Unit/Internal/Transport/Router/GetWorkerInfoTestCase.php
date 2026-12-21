<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Transport\Router;

use DateTimeImmutable;
use PHPUnit\Framework\Attributes\CoversClass;
use React\Promise\Deferred;
use Temporal\DataConverter\RawValue;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Internal\Declaration\Prototype\NexusServicePrototype;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Repository\ArrayRepository;
use Temporal\Internal\Transport\Router\GetWorkerInfo as GetWorkerInfoRoute;
use Temporal\Plugin\PluginRegistry;
use Temporal\Tests\TestCase;
use Temporal\Worker\ServiceCredentials;
use Temporal\Worker\Transport\Command\Server\ServerRequest;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Worker\WorkerInterface;
use Temporal\Worker\WorkerOptions;

#[CoversClass(GetWorkerInfoRoute::class)]
final class GetWorkerInfoTestCase extends TestCase
{
    public function testPayloadListsNexusServicesUnderPascalCaseKey(): void
    {
        $payload = $this->dispatch(['greet', 'farewell']);

        self::assertSame(
            ['TaskQueue', 'Options', 'Workflows', 'Activities', 'PhpSdkVersion', 'Plugins', 'Flags', 'NexusServices'],
            \array_keys($payload),
        );
        self::assertSame(
            [
                ['name' => 'GreetingService', 'operations' => ['greet', 'farewell']],
            ],
            $payload['NexusServices'],
        );
    }

    public function testFlagsContainOnlyApiKey(): void
    {
        $payload = $this->dispatch([]);

        self::assertSame(['ApiKey' => ''], $payload['Flags']);
    }

    /**
     * @param list<string> $operationNames
     * @return array<string, mixed>
     */
    private function dispatch(array $operationNames): array
    {
        $worker = $this->createMock(WorkerInterface::class);
        $worker->method('getID')->willReturn('test-queue');
        $worker->method('getOptions')->willReturn(WorkerOptions::new());
        $worker->method('getWorkflows')->willReturn([]);
        $worker->method('getActivities')->willReturn([]);
        $worker->method('getNexusServices')->willReturn([
            new NexusServicePrototype(
                'GreetingService',
                \array_fill_keys($operationNames, null),
                new \ReflectionClass(\stdClass::class),
            ),
        ]);

        $marshaller = $this->createMock(MarshallerInterface::class);
        $marshaller->method('marshal')->willReturn([]);

        $route = new GetWorkerInfoRoute(
            new ArrayRepository([$worker]),
            $marshaller,
            ServiceCredentials::create(),
            new PluginRegistry(),
        );

        $deferred = new Deferred();
        $request = new ServerRequest('GetWorkerInfo', new TickInfo(new DateTimeImmutable()));
        $route->handle($request, [], $deferred);

        $resolved = null;
        $deferred->promise()->then(static function (mixed $value) use (&$resolved): void {
            $resolved = $value;
        });

        self::assertInstanceOf(ValuesInterface::class, $resolved);
        $values = $resolved->getValues();
        self::assertCount(1, $values);
        \assert($values[0] instanceof RawValue);

        return (array) \json_decode($values[0]->getPayload()->getData(), true, flags: \JSON_THROW_ON_ERROR);
    }
}
