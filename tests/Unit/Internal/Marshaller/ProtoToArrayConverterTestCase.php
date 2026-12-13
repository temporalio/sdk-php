<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller;

use Google\Protobuf\Duration;
use Google\Protobuf\Timestamp;
use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Common\V1\SearchAttributes;
use Temporal\Api\Schedule\V1\Range;
use Temporal\Api\Schedule\V1\Schedule;
use Temporal\Api\Schedule\V1\ScheduleSpec;
use Temporal\Api\Schedule\V1\StructuredCalendarSpec;
use Temporal\Api\Workflowservice\V1\DescribeScheduleResponse;
use Temporal\DataConverter\DataConverter;
use Temporal\Internal\Marshaller\ProtoToArrayConverter;
use Temporal\Internal\Support\DateInterval;

/**
 * @internal
 */
#[\Testo\Codecov\Covers(ProtoToArrayConverter::class)]
final class ProtoToArrayConverterTestCase
{
    #[\Testo\Test]
    public function testRepeatedFieldIsConvertedToArray(): void
    {
        $spec = (new ScheduleSpec())->setStructuredCalendar([$this->structuredCalendar()]);

        $result = $this->converter()->convert($spec);

        \Testo\Assert::array($result['structured_calendar']);
        \Testo\Assert::count($result['structured_calendar'], 1);
    }

    #[\Testo\Test]
    public function testNestedRepeatedFieldIsConvertedToArray(): void
    {
        $response = (new DescribeScheduleResponse())->setSchedule(
            (new Schedule())->setSpec(
                (new ScheduleSpec())->setStructuredCalendar([$this->structuredCalendar()]),
            ),
        );

        $result = $this->converter()->convert($response);

        \Testo\Assert::array($result['schedule']['spec']['structured_calendar']);
    }

    #[\Testo\Test]
    public function testRepeatedFieldOfMessagesIsConvertedElementWise(): void
    {
        $spec = (new StructuredCalendarSpec())->setSecond([
            (new Range())->setStart(1)->setEnd(2)->setStep(3),
        ]);

        $result = $this->converter()->convert($spec);

        \Testo\Assert::same($result['second'][0]['start'], 1);
        \Testo\Assert::same($result['second'][0]['end'], 2);
        \Testo\Assert::same($result['second'][0]['step'], 3);
    }

    #[\Testo\Test]
    public function testEmptyRepeatedFieldIsConvertedToEmptyArray(): void
    {
        $result = $this->converter()->convert(new ScheduleSpec());

        \Testo\Assert::same($result['structured_calendar'], []);
    }

    #[\Testo\Test]
    public function testTimestampKeepsLeadingZerosOfMicroseconds(): void
    {
        $timestamp = (new Timestamp())->setSeconds(1700000000)->setNanos(5_000_000);

        $result = $this->converter()->convert($timestamp);

        \Testo\Assert::same($result->format('U.u'), '1700000000.005000');
    }

    public static function provideDurations(): iterable
    {
        yield '40 days' => [40 * 86400, 0];
        yield '365 days' => [365 * 86400, 0];
        yield 'one day with fraction' => [90061, 500_000_000];
    }

    #[\Testo\Data\DataProvider('provideDurations')]
    #[\Testo\Test]
    public function testDurationConvertsBackToTheSameDuration(int $seconds, int $nanos): void
    {
        $duration = (new Duration())->setSeconds($seconds)->setNanos($nanos);

        $result = DateInterval::toDuration($this->converter()->convert($duration));

        \Testo\Assert::same([(int) $result->getSeconds(), $result->getNanos()], [$seconds, $nanos]);
    }

    #[\Testo\Test]
    public function testMapFieldIsConvertedToArray(): void
    {
        $attributes = new SearchAttributes();
        $attributes->getIndexedFields()['foo'] = (new Payload())
            ->setMetadata(['encoding' => 'json/plain'])
            ->setData('"bar"');

        $result = $this->converter()->convert($attributes);

        \Testo\Assert::same($result->getValue('foo'), 'bar');
    }

    private function structuredCalendar(): StructuredCalendarSpec
    {
        return (new StructuredCalendarSpec())
            ->setSecond([(new Range())->setStart(0)->setEnd(0)->setStep(1)])
            ->setComment('every minute');
    }

    private function converter(): ProtoToArrayConverter
    {
        return new ProtoToArrayConverter(DataConverter::createDefault());
    }
}
