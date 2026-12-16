<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller;

use Google\Protobuf\Duration;
use Google\Protobuf\Timestamp;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Common\V1\SearchAttributes;
use Temporal\Api\Schedule\V1\Range;
use Temporal\Api\Schedule\V1\Schedule;
use Temporal\Api\Schedule\V1\ScheduleSpec;
use Temporal\Api\Schedule\V1\StructuredCalendarSpec;
use Temporal\Api\Sdk\V1\UserMetadata;
use Temporal\Api\Workflowservice\V1\DescribeScheduleResponse;
use Temporal\DataConverter\DataConverter;
use Temporal\Internal\Marshaller\ProtoToArrayConverter;
use Temporal\Internal\Support\DateInterval;

/**
 * @internal
 */
#[CoversClass(ProtoToArrayConverter::class)]
final class ProtoToArrayConverterTestCase extends TestCase
{
    public function testRepeatedFieldIsConvertedToArray(): void
    {
        $spec = (new ScheduleSpec())->setStructuredCalendar([$this->structuredCalendar()]);

        $result = $this->converter()->convert($spec);

        $this->assertIsArray($result['structured_calendar']);
        $this->assertCount(1, $result['structured_calendar']);
    }

    public function testNestedRepeatedFieldIsConvertedToArray(): void
    {
        $response = (new DescribeScheduleResponse())->setSchedule(
            (new Schedule())->setSpec(
                (new ScheduleSpec())->setStructuredCalendar([$this->structuredCalendar()]),
            ),
        );

        $result = $this->converter()->convert($response);

        $this->assertIsArray($result['schedule']['spec']['structured_calendar']);
    }

    public function testRepeatedFieldOfMessagesIsConvertedElementWise(): void
    {
        $spec = (new StructuredCalendarSpec())->setSecond([
            (new Range())->setStart(1)->setEnd(2)->setStep(3),
        ]);

        $result = $this->converter()->convert($spec);

        $this->assertSame(1, $result['second'][0]['start']);
        $this->assertSame(2, $result['second'][0]['end']);
        $this->assertSame(3, $result['second'][0]['step']);
    }

    public function testEmptyRepeatedFieldIsConvertedToEmptyArray(): void
    {
        $result = $this->converter()->convert(new ScheduleSpec());

        $this->assertSame([], $result['structured_calendar']);
    }

    public function testTimestampKeepsLeadingZerosOfMicroseconds(): void
    {
        $timestamp = (new Timestamp())->setSeconds(1700000000)->setNanos(5_000_000);

        $result = $this->converter()->convert($timestamp);

        $this->assertSame('1700000000.005000', $result->format('U.u'));
    }

    public static function provideDurations(): iterable
    {
        yield '40 days' => [40 * 86400, 0];
        yield '365 days' => [365 * 86400, 0];
        yield 'one day with fraction' => [90061, 500_000_000];
    }

    #[DataProvider('provideDurations')]
    public function testDurationConvertsBackToTheSameDuration(int $seconds, int $nanos): void
    {
        $duration = (new Duration())->setSeconds($seconds)->setNanos($nanos);

        $result = DateInterval::toDuration($this->converter()->convert($duration));

        $this->assertSame([$seconds, $nanos], [(int) $result->getSeconds(), $result->getNanos()]);
    }

    public function testMapFieldIsConvertedToArray(): void
    {
        $attributes = new SearchAttributes();
        $attributes->getIndexedFields()['foo'] = (new Payload())
            ->setMetadata(['encoding' => 'json/plain'])
            ->setData('"bar"');

        $result = $this->converter()->convert($attributes);

        $this->assertSame('bar', $result->getValue('foo'));
    }

    public static function providePartialUserMetadata(): iterable
    {
        $payload = (new Payload())
            ->setMetadata(['encoding' => 'json/plain'])
            ->setData('"text"');

        yield 'summary only' => [(new UserMetadata())->setSummary($payload), 'text', ''];
        yield 'details only' => [(new UserMetadata())->setDetails($payload), '', 'text'];
        yield 'empty' => [new UserMetadata(), '', ''];
    }

    #[DataProvider('providePartialUserMetadata')]
    public function testUserMetadataWithUnsetPayloads(UserMetadata $metadata, string $summary, string $details): void
    {
        $result = $this->converter()->convert($metadata);

        $this->assertSame(['summary' => $summary, 'details' => $details], $result);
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
