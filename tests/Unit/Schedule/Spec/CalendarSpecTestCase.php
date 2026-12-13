<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule\Spec;

use Temporal\Client\Schedule\Spec\CalendarSpec;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\Spec\CalendarSpec::class)]
class CalendarSpecTestCase
{
    #[\Testo\Test]
    public function testWithSecondString(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withSecond('1,2,3');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->second, '*', 'default value was not changed');
        \Testo\Assert::same($new->second, '1,2,3');
    }

    #[\Testo\Test]
    public function testWithSecondInt(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withSecond(45);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->second, '*', 'default value was not changed');
        \Testo\Assert::same($new->second, '45');
    }

    #[\Testo\Test]
    public function testWithMinuteString(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withMinute('1,2,3');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->minute, '*', 'default value was not changed');
        \Testo\Assert::same($new->minute, '1,2,3');
    }

    #[\Testo\Test]
    public function testWithMinuteInt(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withMinute(45);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->minute, '*', 'default value was not changed');
        \Testo\Assert::same($new->minute, '45');
    }

    #[\Testo\Test]
    public function testWithHourString(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withHour('1,2,3');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->hour, '*', 'default value was not changed');
        \Testo\Assert::same($new->hour, '1,2,3');
    }

    #[\Testo\Test]
    public function testWithHourInt(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withHour(12);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->hour, '*', 'default value was not changed');
        \Testo\Assert::same($new->hour, '12');
    }

    #[\Testo\Test]
    public function testWithDayOfMonthString(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withDayOfMonth('1,2,3');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->dayOfMonth, '*', 'default value was not changed');
        \Testo\Assert::same($new->dayOfMonth, '1,2,3');
    }

    #[\Testo\Test]
    public function testWithDayOfMonthInt(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withDayOfMonth(15);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->dayOfMonth, '*', 'default value was not changed');
        \Testo\Assert::same($new->dayOfMonth, '15');
    }

    #[\Testo\Test]
    public function testWithMonthString(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withMonth('1,2,3');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->month, '*', 'default value was not changed');
        \Testo\Assert::same($new->month, '1,2,3');
    }

    #[\Testo\Test]
    public function testWithMonthInt(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withMonth(6);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->month, '*', 'default value was not changed');
        \Testo\Assert::same($new->month, '6');
    }

    #[\Testo\Test]
    public function testWithYearString(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withYear('2020-2028');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->year, '*', 'default value was not changed');
        \Testo\Assert::same($new->year, '2020-2028');
    }

    #[\Testo\Test]
    public function testWithYearInt(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withYear(2024);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->year, '*', 'default value was not changed');
        \Testo\Assert::same($new->year, '2024');
    }

    #[\Testo\Test]
    public function testWithDayOfWeekString(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withDayOfWeek('1,2,3');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->dayOfWeek, '*', 'default value was not changed');
        \Testo\Assert::same($new->dayOfWeek, '1,2,3');
    }

    #[\Testo\Test]
    public function testWithDayOfWeekInt(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withDayOfWeek(5);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->dayOfWeek, '*', 'default value was not changed');
        \Testo\Assert::same($new->dayOfWeek, '5');
    }

    #[\Testo\Test]
    public function testWithComment(): void
    {
        $init = CalendarSpec::new();

        $new = $init->withComment('foo');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->comment, '', 'default value was not changed');
        \Testo\Assert::same($new->comment, 'foo');
    }
}
