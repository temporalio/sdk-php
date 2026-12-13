<?php

declare(strict_types=1);

namespace Schedule;

use Temporal\Client\Schedule\BackfillPeriod;
use Temporal\Client\Schedule\Policy\ScheduleOverlapPolicy;
use Temporal\Client\Schedule\ScheduleOptions;
use Temporal\DataConverter\EncodedCollection;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\ScheduleOptions::class)]
class ScheduleOptionsTestCase
{
    #[\Testo\Test]
    public function testWithNamespace(): void
    {
        $init = ScheduleOptions::new();

        $new = $init->withNamespace('foo');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::null($init->namespace, 'default value was not changed');
        \Testo\Assert::same($new->namespace, 'foo');
    }

    #[\Testo\Test]
    public function testWithTriggerImmediately(): void
    {
        $init = ScheduleOptions::new();

        $new = $init->withTriggerImmediately(true);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::false($init->triggerImmediately, 'default value was not changed');
        \Testo\Assert::true($new->triggerImmediately);
    }

    #[\Testo\Test]
    public function testWithBackfills(): void
    {
        $init = ScheduleOptions::new();
        $values = [
            BackfillPeriod::new('2021-01-01T00:00:00', '2021-01-02T00:00:00'),
            BackfillPeriod::new('2021-01-03T00:00:00', '2021-01-04T00:00:00', ScheduleOverlapPolicy::BufferOne),
        ];

        $new = $init->withBackfills(...$values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->backfills, [], 'value was not changed');
        \Testo\Assert::same($new->backfills, $values);
    }

    #[\Testo\Test]
    public function testWithAddedBackfills(): void
    {
        $init = ScheduleOptions::new();
        $values = [
            BackfillPeriod::new('2021-01-01T00:00:00', '2021-01-02T00:00:00'),
            BackfillPeriod::new('2021-01-03T00:00:00', '2021-01-04T00:00:00', ScheduleOverlapPolicy::BufferOne),
        ];

        $new0 = $init->withAddedBackfill($values[0]);
        $new1 = $new0->withAddedBackfill($values[1]);

        \Testo\Assert::notSame($new0, $init, 'immutable method clones object');
        \Testo\Assert::notSame($new0, $new1, 'immutable method clones object');
        \Testo\Assert::same($init->backfills, [], 'default value was not changed');
        \Testo\Assert::same($new0->backfills, [$values[0]]);
        \Testo\Assert::same($new1->backfills, $values);
    }

    public static function provideEncodedValues(): iterable
    {
        yield 'array' => [['foo' => 'bar'], ['foo' => 'bar']];
        yield 'generator' => [(static fn() => yield from ['foo' => 'bar'])(), ['foo' => 'bar']];
        yield 'encoded collection' => [EncodedCollection::fromValues(['foo' => 'bar']), ['foo' => 'bar']];
        yield 'change array' => [['foo' => 'bar'], ['foo' => 'bar'], ['baz' => 'qux'], ['baz' => 'qux']];
        yield 'change generator' => [
            (static fn() => yield from ['foo' => 'bar'])(),
            ['foo' => 'bar'],
            (static fn() => yield from ['baz' => 'qux'])(),
            ['baz' => 'qux'],
        ];
        yield 'change encoded collection' => [
            EncodedCollection::fromValues(['foo' => 'bar']),
            ['foo' => 'bar'],
            EncodedCollection::fromValues(['baz' => 'qux']),
            ['baz' => 'qux'],
        ];
        yield 'clear' => [[], [], ['foo' => 'bar'], ['foo' => 'bar']];
    }

    #[\Testo\Data\DataProvider('provideEncodedValues')]
    #[\Testo\Test]
    public function testWithMemo(mixed $values, array $expect, mixed $initValues = null, array $initExpect = []): void
    {
        $init = ScheduleOptions::new();
        $initValues === null or $init = $init->withMemo($initValues);

        $new = $init->withMemo($values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->memo, \count($initExpect), 'init value was not changed');
        \Testo\Assert::same($init->memo->getValues(), $initExpect, 'init value was not changed');
        \Testo\Assert::count($new->memo, \count($expect));
        \Testo\Assert::same($new->memo->getValues(), $expect);
    }

    #[\Testo\Data\DataProvider('provideEncodedValues')]
    #[\Testo\Test]
    public function testWithSearchAttributes(mixed $values, array $expect, mixed $initValues = null, array $initExpect = []): void
    {
        $init = ScheduleOptions::new();
        $initValues === null or $init = $init->withSearchAttributes($initValues);

        $new = $init->withSearchAttributes($values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->searchAttributes, \count($initExpect), 'init value was not changed');
        \Testo\Assert::same($init->searchAttributes->getValues(), $initExpect, 'init value was not changed');
        \Testo\Assert::count($new->searchAttributes, \count($expect));
        \Testo\Assert::same($new->searchAttributes->getValues(), $expect);
    }
}
