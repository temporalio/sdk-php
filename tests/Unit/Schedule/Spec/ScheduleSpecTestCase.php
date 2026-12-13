<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule\Spec;

use Temporal\Client\Schedule\Spec\CalendarSpec;
use Temporal\Client\Schedule\Spec\IntervalSpec;
use Temporal\Client\Schedule\Spec\Range;
use Temporal\Client\Schedule\Spec\ScheduleSpec;
use Temporal\Client\Schedule\Spec\StructuredCalendarSpec;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\Spec\ScheduleSpec::class)]
class ScheduleSpecTestCase
{
    #[\Testo\Test]
    public function testWithTimezoneName(): void
    {
        $init = ScheduleSpec::new();

        $new = $init->withTimezoneName('UTC');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->timezoneName, '', 'init value was not changed');
        \Testo\Assert::same($new->timezoneName, 'UTC');
    }

    #[\Testo\Test]
    public function testWithTimezoneData(): void
    {
        $init = ScheduleSpec::new();

        $new = $init->withTimezoneData('+01:00');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->timezoneData, '', 'init value was not changed');
        \Testo\Assert::same($new->timezoneData, '+01:00');
    }

    #[\Testo\Data\DataProvider('provideStartEndTime')]
    #[\Testo\Test]
    public function testWithStartTime(
        mixed $withValue,
        ?string $expectedValue,
        mixed $initValue = null,
        ?string $expectedInitValue = null
    ): void {
        $init = ScheduleSpec::new();
        $init === null or $init = $init->withStartTime($initValue);

        $new = $init->withStartTime($withValue);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->startTime?->format(\DateTimeInterface::ATOM), $expectedInitValue, 'init value was not changed');
        \Testo\Assert::same($new->startTime?->format(\DateTimeInterface::ATOM), $expectedValue);
    }

    #[\Testo\Data\DataProvider('provideStartEndTime')]
    #[\Testo\Test]
    public function testWithEndTime(
        mixed $withValue,
        ?string $expectedValue,
        mixed $initValue = null,
        ?string $expectedInitValue = null
    ): void {
        $init = ScheduleSpec::new();
        $init === null or $init = $init->withStartTime($initValue);

        $new = $init->withStartTime($withValue);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->startTime?->format(\DateTimeInterface::ATOM), $expectedInitValue, 'init value was not changed');
        \Testo\Assert::same($new->startTime?->format(\DateTimeInterface::ATOM), $expectedValue);
    }

    public static function provideStartEndTime(): iterable
    {
        yield 'string' => ['2024-10-01T00:00:00Z', '2024-10-01T00:00:00+00:00'];
        yield 'datetime' => [new \DateTimeImmutable('2024-10-01T00:00:00Z'), '2024-10-01T00:00:00+00:00'];
        yield 'unset' => [null, null, '2024-10-01T00:00:00Z', '2024-10-01T00:00:00+00:00'];
    }

    #[\Testo\Data\DataProvider('provideJitter')]
    #[\Testo\Test]
    public function testWithJitter(
        mixed $withValue,
        string $expectedValue,
        mixed $initValue = null,
        string $expectedInitValue = '0/0/0/0/0/0'
    ): void {
        $init = ScheduleSpec::new();
        $init === null or $init = $init->withJitter($initValue);

        $new = $init->withJitter($withValue);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->jitter->format('%y/%m/%d/%h/%i/%s'), $expectedInitValue, 'init value was not changed');
        \Testo\Assert::same($new->jitter->format('%y/%m/%d/%h/%i/%s'), $expectedValue);
    }

    public static function provideJitter(): iterable
    {
        yield 'string' => ['10m', '0/0/0/0/10/0'];
        yield 'int' => [10, '0/0/0/0/0/10'];
        yield 'interval' => [new \DateInterval('PT10M'), '0/0/0/0/10/0'];
        yield 'null' => [null, '0/0/0/0/0/0', '10m', '0/0/0/0/10/0'];
    }

    #[\Testo\Test]
    public function testWithCalendarList(): void
    {
        $init = ScheduleSpec::new();
        $calendars =[
            CalendarSpec::new()->withSecond(6)->withMinute('*/6'),
            CalendarSpec::new()->withSecond(6)->withMinute('*/5'),
        ];

        $new = $init->withCalendarList(...$calendars);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->calendarList, [], 'init value was not changed');
        \Testo\Assert::same($new->calendarList, $calendars);
    }

    #[\Testo\Test]
    public function testWithCalendarListUnset(): void
    {
        $calendars =[
            CalendarSpec::new()->withSecond(6)->withMinute('*/6'),
            CalendarSpec::new()->withSecond(6)->withMinute('*/5'),
        ];
        $init = ScheduleSpec::new()->withCalendarList(...$calendars);

        $new = $init->withCalendarList();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->calendarList, $calendars, 'init value was not changed');
        \Testo\Assert::same($new->calendarList, []);
    }

    #[\Testo\Test]
    public function testWithAddedCalendar(): void
    {
        $init = ScheduleSpec::new()->withCalendarList(
            CalendarSpec::new()->withSecond(6)->withMinute('*/6')
        );

        $new = $init->withAddedCalendar(
            CalendarSpec::new()->withSecond(6)->withMinute('*/5')
        );

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->calendarList, 1);
        \Testo\Assert::same($init->calendarList[0]->minute, '*/6');
        \Testo\Assert::count($new->calendarList, 2);
        \Testo\Assert::same($new->calendarList[0]->minute, '*/6');
        \Testo\Assert::same($new->calendarList[1]->minute, '*/5');
    }

    #[\Testo\Test]
    public function testWithCronStringList(): void
    {
        $init = ScheduleSpec::new();

        $new = $init->withCronStringList('0 12 * * 5', new class implements \Stringable {
            public function __toString(): string
            {
                return '0 12 * * 1';
            }
        });

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->cronStringList, [], 'init value was not changed');
        \Testo\Assert::same($new->cronStringList, ['0 12 * * 5', '0 12 * * 1']);
    }

    #[\Testo\Test]
    public function testWithCronStringListUnset(): void
    {
        $init = ScheduleSpec::new()->withCronStringList('0 12 * * 5', '0 12 * * 1');

        $new = $init->withCronStringList();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->cronStringList, ['0 12 * * 5', '0 12 * * 1'], 'init value was not changed');
        \Testo\Assert::same($new->cronStringList, []);
    }

    #[\Testo\Test]
    public function testWithAddedCronString(): void
    {
        $init = ScheduleSpec::new()->withCronStringList('0 12 * * 5');

        $new = $init->withAddedCronString('0 12 * * 1')
            ->withAddedCronString(new class implements \Stringable {
                public function __toString(): string
                {
                    return '0 12 * * 2';
                }
            });

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->cronStringList, ['0 12 * * 5'], 'init value was not changed');
        \Testo\Assert::same($new->cronStringList, ['0 12 * * 5', '0 12 * * 1', '0 12 * * 2']);
    }

    #[\Testo\Test]
    public function testWithIntervalList(): void
    {
        $init = ScheduleSpec::new();

        $new = $init->withIntervalList('P2Y', 5, new \DateInterval('PT3M'), IntervalSpec::new(5));

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->intervalList, [], 'init value was not changed');
        \Testo\Assert::same($new->intervalList[0]->interval->format('%y/%m/%d/%h/%i/%s'), '2/0/0/0/0/0');
        \Testo\Assert::same($new->intervalList[1]->interval->format('%y/%m/%d/%h/%i/%s'), '0/0/0/0/0/5');
        \Testo\Assert::same($new->intervalList[2]->interval->format('%y/%m/%d/%h/%i/%s'), '0/0/0/0/3/0');
        \Testo\Assert::same($new->intervalList[3]->interval->format('%y/%m/%d/%h/%i/%s'), '0/0/0/0/0/5');
    }

    #[\Testo\Test]
    public function testWithIntervalListUnset(): void
    {
        $init = ScheduleSpec::new()->withIntervalList('P2Y', 5, new \DateInterval('PT3M'), IntervalSpec::new(6));

        $new = $init->withIntervalList();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->intervalList, 4);
        \Testo\Assert::same($init->intervalList[0]->interval->format('%y/%m/%d/%h/%i/%s'), '2/0/0/0/0/0');
        \Testo\Assert::same($init->intervalList[1]->interval->format('%y/%m/%d/%h/%i/%s'), '0/0/0/0/0/5');
        \Testo\Assert::same($init->intervalList[2]->interval->format('%y/%m/%d/%h/%i/%s'), '0/0/0/0/3/0');
        \Testo\Assert::same($init->intervalList[3]->interval->format('%y/%m/%d/%h/%i/%s'), '0/0/0/0/0/6');
        \Testo\Assert::same($new->intervalList, []);
    }

    #[\Testo\Test]
    public function testWithAddedInterval(): void
    {
        $init = ScheduleSpec::new()->withIntervalList('P2Y');

        $new = $init
            ->withAddedInterval('P3Y')
            ->withAddedInterval(5)
            ->withAddedInterval(new \DateInterval('PT3M'))
            ->withAddedInterval(IntervalSpec::new(6));

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->intervalList, 1);
        \Testo\Assert::same($init->intervalList[0]->interval->format('%y/%m/%d/%h/%i/%s'), '2/0/0/0/0/0');
        \Testo\Assert::count($new->intervalList, 5);
        \Testo\Assert::same($new->intervalList[0]->interval->format('%y/%m/%d/%h/%i/%s'), '2/0/0/0/0/0');
        \Testo\Assert::same($new->intervalList[1]->interval->format('%y/%m/%d/%h/%i/%s'), '3/0/0/0/0/0');
        \Testo\Assert::same($new->intervalList[2]->interval->format('%y/%m/%d/%h/%i/%s'), '0/0/0/0/0/5');
        \Testo\Assert::same($new->intervalList[3]->interval->format('%y/%m/%d/%h/%i/%s'), '0/0/0/0/3/0');
        \Testo\Assert::same($new->intervalList[4]->interval->format('%y/%m/%d/%h/%i/%s'), '0/0/0/0/0/6');
    }

    #[\Testo\Test]
    public function testWithStructuredCalendarList(): void
    {
        $init = ScheduleSpec::new();
        $values = [
            StructuredCalendarSpec::new()->withHours(Range::new(1, 12, 2)),
            StructuredCalendarSpec::new()->withDaysOfWeek(Range::new(1, 5)),
        ];

        $new = $init->withStructuredCalendarList(...$values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->structuredCalendarList, [], 'init value was not changed');
        \Testo\Assert::same($new->structuredCalendarList, $values);
    }

    #[\Testo\Test]
    public function testWithStructuredCalendarListUnset(): void
    {
        $values = [
            StructuredCalendarSpec::new()->withHours(Range::new(1, 12, 2)),
            StructuredCalendarSpec::new()->withDaysOfWeek(Range::new(1, 5)),
        ];
        $init = ScheduleSpec::new()->withStructuredCalendarList(...$values);

        $new = $init->withStructuredCalendarList();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->structuredCalendarList, $values, 'init value was not changed');
        \Testo\Assert::same($new->structuredCalendarList, []);
    }

    #[\Testo\Test]
    public function testWithAddedStructuredCalendar(): void
    {
        $init = ScheduleSpec::new()->withStructuredCalendarList(
            StructuredCalendarSpec::new()->withHours($r1 = Range::new(1, 12, 2))
        );

        $new = $init->withAddedStructuredCalendar(
            StructuredCalendarSpec::new()->withDaysOfWeek($r2 = Range::new(1, 5))
        );

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->structuredCalendarList, 1);
        \Testo\Assert::same($init->structuredCalendarList[0]->hours, [$r1]);
        \Testo\Assert::count($new->structuredCalendarList, 2);
        \Testo\Assert::same($new->structuredCalendarList[0]->hours, [$r1]);
        \Testo\Assert::same($new->structuredCalendarList[1]->daysOfWeek, [$r2]);
    }
}
