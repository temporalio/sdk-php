<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule\Spec;

use Temporal\Client\Schedule\Spec\Range;
use Temporal\Client\Schedule\Spec\StructuredCalendarSpec;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\Spec\StructuredCalendarSpec::class)]
class StructuredCalendarSpecTestCase
{
    #[\Testo\Test]
    public function testWithSeconds(): void
    {
        $init = StructuredCalendarSpec::new();
        $values = [
            Range::new(1, 60, 5),
            Range::new(1, 60, 6),
        ];

        $new = $init->withSeconds(...$values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->seconds, [], 'init value was not changed');
        \Testo\Assert::same($new->seconds, $values);
    }

    #[\Testo\Test]
    public function testWithSecondsUnset(): void
    {
        $values = [
            Range::new(1, 60, 5),
            Range::new(1, 60, 6),
        ];
        $init = StructuredCalendarSpec::new()->withSeconds(...$values);

        $new = $init->withSeconds();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->seconds, $values, 'init value was not changed');
        \Testo\Assert::same($new->seconds, []);
    }

    #[\Testo\Test]
    public function testWithAddedSecond(): void
    {
        $init = StructuredCalendarSpec::new()->withSeconds(
            $r1 = Range::new(1, 60, 5)
        );

        $new = $init->withAddedSecond(
            $r2 = Range::new(1, 60, 6)
        );

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->seconds, 1);
        \Testo\Assert::same($init->seconds[0], $r1);
        \Testo\Assert::count($new->seconds, 2);
        \Testo\Assert::same($new->seconds[0], $r1);
        \Testo\Assert::same($new->seconds[1], $r2);
    }

    #[\Testo\Test]
    public function testWithMinutes(): void
    {
        $init = StructuredCalendarSpec::new();
        $values = [
            Range::new(1, 60, 5),
            Range::new(1, 60, 6),
        ];

        $new = $init->withMinutes(...$values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->minutes, [], 'init value was not changed');
        \Testo\Assert::same($new->minutes, $values);
    }

    #[\Testo\Test]
    public function testWithMinutesUnset(): void
    {
        $values = [
            Range::new(1, 60, 5),
            Range::new(1, 60, 6),
        ];
        $init = StructuredCalendarSpec::new()->withMinutes(...$values);

        $new = $init->withMinutes();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->minutes, $values, 'init value was not changed');
        \Testo\Assert::same($new->minutes, []);
    }

    #[\Testo\Test]
    public function testWithAddedMinute(): void
    {
        $init = StructuredCalendarSpec::new()->withMinutes(
            $r1 = Range::new(1, 60, 5)
        );

        $new = $init->withAddedMinute(
            $r2 = Range::new(1, 60, 6)
        );

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->minutes, 1);
        \Testo\Assert::same($init->minutes[0], $r1);
        \Testo\Assert::count($new->minutes, 2);
        \Testo\Assert::same($new->minutes[0], $r1);
        \Testo\Assert::same($new->minutes[1], $r2);
    }

    #[\Testo\Test]
    public function testWithHours(): void
    {
        $init = StructuredCalendarSpec::new();
        $values = [
            Range::new(1, 24, 3),
            Range::new(1, 24, 2),
        ];

        $new = $init->withHours(...$values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->hours, [], 'init value was not changed');
        \Testo\Assert::same($new->hours, $values);
    }

    #[\Testo\Test]
    public function testWithHoursUnset(): void
    {
        $values = [
            Range::new(1, 24, 3),
            Range::new(1, 24, 2),
        ];
        $init = StructuredCalendarSpec::new()->withHours(...$values);

        $new = $init->withHours();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->hours, $values, 'init value was not changed');
        \Testo\Assert::same($new->hours, []);
    }

    #[\Testo\Test]
    public function testWithAddedHour(): void
    {
        $init = StructuredCalendarSpec::new()->withHours(
            $r1 = Range::new(1, 24, 3)
        );

        $new = $init->withAddedHour(
            $r2 = Range::new(1, 24, 2)
        );

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->hours, 1);
        \Testo\Assert::same($init->hours[0], $r1);
        \Testo\Assert::count($new->hours, 2);
        \Testo\Assert::same($new->hours[0], $r1);
        \Testo\Assert::same($new->hours[1], $r2);
    }

    #[\Testo\Test]
    public function testWithDaysOfMonth(): void
    {
        $init = StructuredCalendarSpec::new();
        $values = [
            Range::new(1, 31, 3),
            Range::new(1, 31, 2),
        ];

        $new = $init->withDaysOfMonth(...$values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->daysOfMonth, [], 'init value was not changed');
        \Testo\Assert::same($new->daysOfMonth, $values);
    }

    #[\Testo\Test]
    public function testWithDaysOfMonthUnset(): void
    {
        $values = [
            Range::new(1, 31, 3),
            Range::new(1, 31, 2),
        ];
        $init = StructuredCalendarSpec::new()->withDaysOfMonth(...$values);

        $new = $init->withDaysOfMonth();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->daysOfMonth, $values, 'init value was not changed');
        \Testo\Assert::same($new->daysOfMonth, []);
    }

    #[\Testo\Test]
    public function testWithAddedDayOfMonth(): void
    {
        $init = StructuredCalendarSpec::new()->withDaysOfMonth(
            $r1 = Range::new(1, 31, 3)
        );

        $new = $init->withAddedDayOfMonth(
            $r2 = Range::new(1, 31, 2)
        );

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->daysOfMonth, 1);
        \Testo\Assert::same($init->daysOfMonth[0], $r1);
        \Testo\Assert::count($new->daysOfMonth, 2);
        \Testo\Assert::same($new->daysOfMonth[0], $r1);
        \Testo\Assert::same($new->daysOfMonth[1], $r2);
    }

    #[\Testo\Test]
    public function testWithMonths(): void
    {
        $init = StructuredCalendarSpec::new();
        $values = [
            Range::new(1, 12, 3),
            Range::new(1, 12, 2),
        ];

        $new = $init->withMonths(...$values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->months, [], 'init value was not changed');
        \Testo\Assert::same($new->months, $values);
    }

    #[\Testo\Test]
    public function testWithMonthsUnset(): void
    {
        $values = [
            Range::new(1, 12, 3),
            Range::new(1, 12, 2),
        ];
        $init = StructuredCalendarSpec::new()->withMonths(...$values);

        $new = $init->withMonths();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->months, $values, 'init value was not changed');
        \Testo\Assert::same($new->months, []);
    }

    #[\Testo\Test]
    public function testWithAddedMonth(): void
    {
        $init = StructuredCalendarSpec::new()->withMonths(
            $r1 = Range::new(1, 12, 3)
        );

        $new = $init->withAddedMonth(
            $r2 = Range::new(1, 12, 2)
        );

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->months, 1);
        \Testo\Assert::same($init->months[0], $r1);
        \Testo\Assert::count($new->months, 2);
        \Testo\Assert::same($new->months[0], $r1);
        \Testo\Assert::same($new->months[1], $r2);
    }

    #[\Testo\Test]
    public function testWithDaysOfWeek(): void
    {
        $init = StructuredCalendarSpec::new();
        $values = [
            Range::new(1, 7, 3),
            Range::new(1, 7, 2),
        ];

        $new = $init->withDaysOfWeek(...$values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->daysOfWeek, [], 'init value was not changed');
        \Testo\Assert::same($new->daysOfWeek, $values);
    }

    #[\Testo\Test]
    public function testWithDaysOfWeekUnset(): void
    {
        $values = [
            Range::new(1, 7, 3),
            Range::new(1, 7, 2),
        ];
        $init = StructuredCalendarSpec::new()->withDaysOfWeek(...$values);

        $new = $init->withDaysOfWeek();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->daysOfWeek, $values, 'init value was not changed');
        \Testo\Assert::same($new->daysOfWeek, []);
    }

    #[\Testo\Test]
    public function testWithAddedDayOfWeek(): void
    {
        $init = StructuredCalendarSpec::new()->withDaysOfWeek(
            $r1 = Range::new(1, 7, 3)
        );

        $new = $init->withAddedDayOfWeek(
            $r2 = Range::new(1, 7, 2)
        );

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->daysOfWeek, 1);
        \Testo\Assert::same($init->daysOfWeek[0], $r1);
        \Testo\Assert::count($new->daysOfWeek, 2);
        \Testo\Assert::same($new->daysOfWeek[0], $r1);
        \Testo\Assert::same($new->daysOfWeek[1], $r2);
    }

    #[\Testo\Test]
    public function testWithYears(): void
    {
        $init = StructuredCalendarSpec::new();
        $values = [
            Range::new(2021, 2042, 3),
            Range::new(2021, 2042, 2),
        ];

        $new = $init->withYears(...$values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->years, [], 'init value was not changed');
        \Testo\Assert::same($new->years, $values);
    }

    #[\Testo\Test]
    public function testWithYearsUnset(): void
    {
        $values = [
            Range::new(2021, 2042, 3),
            Range::new(2021, 2042, 2),
        ];
        $init = StructuredCalendarSpec::new()->withYears(...$values);

        $new = $init->withYears();

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->years, $values, 'init value was not changed');
        \Testo\Assert::same($new->years, []);
    }

    #[\Testo\Test]
    public function testWithAddedYear(): void
    {
        $init = StructuredCalendarSpec::new()->withYears(
            $r1 = Range::new(2021, 2042, 3)
        );

        $new = $init->withAddedYear(
            $r2 = Range::new(2021, 2042, 2)
        );

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->years, 1);
        \Testo\Assert::same($init->years[0], $r1);
        \Testo\Assert::count($new->years, 2);
        \Testo\Assert::same($new->years[0], $r1);
        \Testo\Assert::same($new->years[1], $r2);
    }

    #[\Testo\Test]
    public function testWithComment(): void
    {
        $init = StructuredCalendarSpec::new();
        $new = $init->withComment('test comment');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->comment, '', 'init value was not changed');
        \Testo\Assert::same($new->comment, 'test comment');
    }

    #[\Testo\Test]
    public function testWithoutComment(): void
    {
        $init = StructuredCalendarSpec::new()->withComment('test comment');
        $new = $init->withComment('');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->comment, 'test comment', 'init value was not changed');
        \Testo\Assert::same($new->comment, '');
    }
}
