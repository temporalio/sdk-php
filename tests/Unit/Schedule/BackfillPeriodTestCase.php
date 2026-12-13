<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule;

use Temporal\Client\Schedule\BackfillPeriod;
use Temporal\Client\Schedule\Policy\ScheduleOverlapPolicy;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\BackfillPeriod::class)]
class BackfillPeriodTestCase
{
    #[\Testo\Test]
    public function testCreateFromDatetimeImmutable(): void
    {
        $period = BackfillPeriod::new(
            \DateTimeImmutable::createFromFormat(\DateTimeInterface::ATOM, '2021-01-01T00:00:00+00:00'),
            \DateTimeImmutable::createFromFormat(\DateTimeInterface::ATOM, '2021-01-02T00:00:00+00:00'),
            ScheduleOverlapPolicy::CancelOther,
        );

        \Testo\Assert::same($period->startTime->format(\DateTimeInterface::ATOM), '2021-01-01T00:00:00+00:00');
        \Testo\Assert::same($period->endTime->format(\DateTimeInterface::ATOM), '2021-01-02T00:00:00+00:00');
        \Testo\Assert::same($period->overlapPolicy, ScheduleOverlapPolicy::CancelOther);
    }

    #[\Testo\Test]
    public function testCreateFromString(): void
    {
        $period = BackfillPeriod::new(
            '2021-01-01T00:00:00+00:00',
            '2021-01-02T00:00:00+00:00',
            ScheduleOverlapPolicy::Unspecified,
        );

        \Testo\Assert::same($period->startTime->format(\DateTimeInterface::ATOM), '2021-01-01T00:00:00+00:00');
        \Testo\Assert::same($period->endTime->format(\DateTimeInterface::ATOM), '2021-01-02T00:00:00+00:00');
        \Testo\Assert::same($period->overlapPolicy, ScheduleOverlapPolicy::Unspecified);
    }

    #[\Testo\Test]
    public function testWithStartTimeString(): void
    {
        $init = BackfillPeriod::new('2021-01-01T00:00:00+00:00', '2021-01-02T00:00:00+00:00');

        $period = $init->withStartTime('2021-05-01T00:00:00+00:00');

        \Testo\Assert::notSame($period, $init);
        \Testo\Assert::same($period->startTime->format(\DateTimeInterface::ATOM), '2021-05-01T00:00:00+00:00');
        \Testo\Assert::same($period->endTime->format(\DateTimeInterface::ATOM), '2021-01-02T00:00:00+00:00');
        \Testo\Assert::same($period->overlapPolicy, ScheduleOverlapPolicy::Unspecified);
    }

    #[\Testo\Test]
    public function testWithStartTimeDatetimeImmutable(): void
    {
        $init = BackfillPeriod::new('2021-01-01T00:00:00+00:00', '2021-01-02T00:00:00+00:00');

        $period = $init->withStartTime(
            $dto = \DateTimeImmutable::createFromFormat(\DateTimeInterface::ATOM, '2021-05-01T00:00:00+00:00'),
        );

        \Testo\Assert::notSame($period, $init);
        \Testo\Assert::same($period->startTime, $dto);
        \Testo\Assert::same($period->endTime->format(\DateTimeInterface::ATOM), '2021-01-02T00:00:00+00:00');
        \Testo\Assert::same($period->overlapPolicy, ScheduleOverlapPolicy::Unspecified);
    }

    #[\Testo\Test]
    public function testWithEndTimeString(): void
    {
        $init = BackfillPeriod::new('2021-01-01T00:00:00+00:00', '2021-01-02T00:00:00+00:00');

        $period = $init->withEndTime('2021-05-01T00:00:00+00:00');

        \Testo\Assert::notSame($period, $init);
        \Testo\Assert::same($period->startTime->format(\DateTimeInterface::ATOM), '2021-01-01T00:00:00+00:00');
        \Testo\Assert::same($period->endTime->format(\DateTimeInterface::ATOM), '2021-05-01T00:00:00+00:00');
        \Testo\Assert::same($period->overlapPolicy, ScheduleOverlapPolicy::Unspecified);
    }

    #[\Testo\Test]
    public function testWithEndTimeDatetimeImmutable(): void
    {
        $init = BackfillPeriod::new('2021-01-01T00:00:00+00:00', '2021-01-02T00:00:00+00:00');

        $period = $init->withEndTime(
            $dto = \DateTimeImmutable::createFromFormat(\DateTimeInterface::ATOM, '2021-05-01T00:00:00+00:00'),
        );

        \Testo\Assert::notSame($period, $init);
        \Testo\Assert::same($period->startTime->format(\DateTimeInterface::ATOM), '2021-01-01T00:00:00+00:00');
        \Testo\Assert::same($period->endTime, $dto);
        \Testo\Assert::same($period->overlapPolicy, ScheduleOverlapPolicy::Unspecified);
    }

    #[\Testo\Test]
    public function testWithOverlapPolicy(): void
    {
        $init = BackfillPeriod::new('2021-01-01T00:00:00+00:00', '2021-01-02T00:00:00+00:00');

        $period = $init->withOverlapPolicy(ScheduleOverlapPolicy::CancelOther);

        \Testo\Assert::notSame($period, $init);
        \Testo\Assert::same($init->overlapPolicy, ScheduleOverlapPolicy::Unspecified, 'init overlap policy');
        \Testo\Assert::same($period->startTime->format(\DateTimeInterface::ATOM), '2021-01-01T00:00:00+00:00');
        \Testo\Assert::same($period->endTime->format(\DateTimeInterface::ATOM), '2021-01-02T00:00:00+00:00');
        \Testo\Assert::same($period->overlapPolicy, ScheduleOverlapPolicy::CancelOther);
    }
}
