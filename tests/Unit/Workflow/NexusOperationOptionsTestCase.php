<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Workflow;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Tests\Unit\DTO\AbstractDTOMarshalling;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;

#[CoversClass(NexusOperationOptions::class)]
final class NexusOperationOptionsTestCase extends AbstractDTOMarshalling
{
    public function testNewHasEmptyDefaults(): void
    {
        $options = NexusOperationOptions::new();

        self::assertSame('', $options->endpoint);
        self::assertSame('', $options->service);
        self::assertSame(0, $options->scheduleToCloseTimeout->s);
        self::assertSame(0, $options->scheduleToStartTimeout->s);
        self::assertSame(0, $options->startToCloseTimeout->s);
        self::assertSame(NexusOperationCancellationType::Unspecified, $options->cancellationType);
    }

    public static function setters(): iterable
    {
        yield 'endpoint' => [
            static fn(NexusOperationOptions $o) => $o->withEndpoint('endpoint-1'),
            static fn(NexusOperationOptions $o) => $o->endpoint,
            'endpoint-1',
        ];
        yield 'service' => [
            static fn(NexusOperationOptions $o) => $o->withService('MyService'),
            static fn(NexusOperationOptions $o) => $o->service,
            'MyService',
        ];
        yield 'schedule to close timeout' => [
            static fn(NexusOperationOptions $o) => $o->withScheduleToCloseTimeout(30),
            static fn(NexusOperationOptions $o) => $o->scheduleToCloseTimeout->s,
            30,
        ];
        yield 'schedule to start timeout' => [
            static fn(NexusOperationOptions $o) => $o->withScheduleToStartTimeout(5),
            static fn(NexusOperationOptions $o) => $o->scheduleToStartTimeout->s,
            5,
        ];
        yield 'start to close timeout' => [
            static fn(NexusOperationOptions $o) => $o->withStartToCloseTimeout(10),
            static fn(NexusOperationOptions $o) => $o->startToCloseTimeout->s,
            10,
        ];
        yield 'cancellation type as enum' => [
            static fn(NexusOperationOptions $o) => $o->withCancellationType(NexusOperationCancellationType::TryCancel),
            static fn(NexusOperationOptions $o) => $o->cancellationType,
            NexusOperationCancellationType::TryCancel,
        ];
        yield 'cancellation type as int' => [
            static fn(NexusOperationOptions $o) => $o->withCancellationType(NexusOperationCancellationType::WaitCompleted->value),
            static fn(NexusOperationOptions $o) => $o->cancellationType,
            NexusOperationCancellationType::WaitCompleted,
        ];
        yield 'summary' => [
            static fn(NexusOperationOptions $o) => $o->withSummary('Greet the world'),
            static fn(NexusOperationOptions $o) => $o->summary,
            'Greet the world',
        ];
    }

    #[DataProvider('setters')]
    public function testSetterReturnsUpdatedCopy(\Closure $set, \Closure $get, mixed $expected): void
    {
        $original = NexusOperationOptions::new();

        $updated = $set($original);

        self::assertNotSame($original, $updated);
        self::assertSame($expected, $get($updated));
        self::assertEquals(NexusOperationOptions::new(), $original);
    }

    public static function invalidValues(): iterable
    {
        yield 'empty endpoint' => [
            static fn() => NexusOperationOptions::new()->withEndpoint(''),
            'Nexus Endpoint must not be empty',
        ];
        yield 'reserved endpoint prefix' => [
            static fn() => NexusOperationOptions::new()->withEndpoint('__temporal_endpoint'),
            'Nexus Endpoint "__temporal_endpoint" must not start with "__temporal_"',
        ];
        yield 'empty service' => [
            static fn() => NexusOperationOptions::new()->withService(''),
            'Service Name must not be empty',
        ];
        yield 'reserved service prefix' => [
            static fn() => NexusOperationOptions::new()->withService('__temporal_service'),
            'Service Name "__temporal_service" must not start with "__temporal_"',
        ];
    }

    #[DataProvider('invalidValues')]
    public function testSetterRejectsInvalidValue(\Closure $set, string $message): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage($message);

        $set();
    }

    public function testMarshalsNewTimeoutsUnderWireKeys(): void
    {
        $options = NexusOperationOptions::new()
            ->withScheduleToStartTimeout(5)
            ->withStartToCloseTimeout(10);

        $marshalled = $this->marshal($options);

        self::assertSame(5_000_000_000, $marshalled['scheduleToStartTimeout']);
        self::assertSame(10_000_000_000, $marshalled['startToCloseTimeout']);
    }

    public function testMarshalsSummaryUnderWireKey(): void
    {
        $marshalled = $this->marshal(NexusOperationOptions::new()->withSummary('Greet the world'));

        self::assertSame('Greet the world', $marshalled['summary']);
    }
}
