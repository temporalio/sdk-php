<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Support;

use Carbon\CarbonInterval;
use Temporal\Internal\Support\DateInterval;

#[\Testo\Codecov\Covers(DateInterval::class)]
final class DateIntervalTestCase
{
    public static function provideValuesToParse(): iterable
    {
        yield [1, DateInterval::FORMAT_MICROSECONDS, 1, '0/0/0/0'];
        yield [1, DateInterval::FORMAT_MILLISECONDS, 1_000, '0/0/0/0'];
        yield [0.25, DateInterval::FORMAT_SECONDS, 250_000, '0/0/0/0'];
        yield [1, DateInterval::FORMAT_SECONDS, 1_000_000, '0/0/0/1'];
        yield [1.25, DateInterval::FORMAT_SECONDS, 1_250_000, '0/0/0/1'];
        yield [1.8, DateInterval::FORMAT_SECONDS, 1_800_000, '0/0/0/1'];
        yield [1, DateInterval::FORMAT_MINUTES, 60_000_000, '0/0/1/0'];
        yield [1.5, DateInterval::FORMAT_MINUTES, 90_000_000, '0/0/1/30'];
        yield [1, DateInterval::FORMAT_HOURS, 3_600_000_000, '0/1/0/0'];
        yield [1, DateInterval::FORMAT_DAYS, 86_400_000_000, '1/0/0/0'];
        yield [1, DateInterval::FORMAT_WEEKS, 604_800_000_000, '7/0/0/0'];
        yield [(0.1 + 0.7) * 10.0, DateInterval::FORMAT_SECONDS, 8_000_000, '0/0/0/8'];
        yield [(0.1 + 0.7) * 10.0, DateInterval::FORMAT_DAYS, 691200000000, '8/0/0/0'];
        yield [(0.1 + 0.7) * 10.0, DateInterval::FORMAT_WEEKS, 4838400000000, '56/0/0/0'];
        yield [null, DateInterval::FORMAT_MILLISECONDS, 0, '0/0/0/0'];
    }

    public static function provideIso8601DurationFormats(): \Generator
    {
        // Valid ISO 8601 duration formats
        yield 'two days' => ['P2D', true];
        yield 'two seconds' => ['PT2S', true];
        yield 'six years five minutes' => ['P6YT5M', true];
        yield 'three months' => ['P3M', true];
        yield 'three minutes' => ['PT3M', true];
        yield 'full format' => ['P1Y2M3DT4H5M6S', true];
        yield 'weeks only' => ['P2W', true];
        yield 'hours and minutes' => ['PT1H30M', true];
        yield 'days and hours' => ['P1DT12H', true];
        yield 'alternative datetime format' => ['P0001-00-00T00:00:00', true];
        yield 'decimal seconds' => ['PT1.5S', true];

        // Invalid formats (Carbon-specific or non-ISO 8601)
        yield 'only period marker' => ['P', false];
        yield 'only period and time marker' => ['PT', false];
        yield 'natural language' => ['2 days', false];
        yield 'human readable' => ['1 hour 30 minutes', false];
        yield 'no period marker' => ['2D', false];
        yield 'wrong order' => ['P4D1Y', false];
        yield 'time without T' => ['P1H30M', false];
        yield 'negative value' => ['P-2D', false];
        yield 'negative prefix' => ['-P2D', false];
        yield 'spaces' => ['P 2 D', false];
        yield 'lowercase' => ['p2d', false];
    }

    #[\Testo\Data\DataProvider('provideValuesToParse')]
    #[\Testo\Test]
    public function testParse(mixed $value, string $format, int $microseconds, string $formatted): void
    {
        $i = DateInterval::parse($value, $format);

        \Testo\Assert::same((int) $i->totalMicroseconds, $microseconds);
        \Testo\Assert::same($i->format('%d/%h/%i/%s'), $formatted);
        if ($i->totalMicroseconds > 1_000_000) {
            \Testo\Assert::numeric($i->totalSeconds)->greaterThan(0);
        }
    }

    #[\Testo\Test]
    public function testParseAndFormat(): void
    {
        $i = DateInterval::parse(6_200, DateInterval::FORMAT_MILLISECONDS);

        \Testo\Assert::same((int) $i->totalMicroseconds, 6_200_000);
        \Testo\Assert::same($i->format('%y/%h/%i/%s'), '0/0/0/6');
    }

    #[\Testo\Test]
    public function testParseFromDuration(): void
    {
        $duration = (new \Google\Protobuf\Duration())
            ->setSeconds(5124)
            ->setNanos(123456000);

        $i = DateInterval::parse($duration);

        \Testo\Assert::same((int) $i->totalSeconds, 5124);
        \Testo\Assert::same($i->microseconds, 123_456);
    }

    #[\Testo\Test]
    public function testParseWithFractionalHours(): void
    {
        $i = DateInterval::parse(1.5, DateInterval::FORMAT_HOURS);

        \Testo\Assert::same($i->format('%d/%h/%i/%s'), '0/1/30/0');
    }

    #[\Testo\Test]
    public function testParseWithFractionalDays(): void
    {
        $i = DateInterval::parse(1.5, DateInterval::FORMAT_DAYS);

        \Testo\Assert::same($i->format('%d/%h/%i/%s'), '1/12/0/0');
    }

    #[\Testo\Test]
    public function testParseWithFractionalWeeks(): void
    {
        $i = DateInterval::parse(0.5, DateInterval::FORMAT_WEEKS);

        \Testo\Assert::same($i->format('%d/%h/%i/%s'), '3/12/0/0');
    }

    #[\Testo\Test]
    public function testParseInvalidType(): void
    {
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Unrecognized date time interval format');

        DateInterval::parse(new \stdClass());
    }

    #[\Testo\Test]
    public function testParseInvalidFormat(): void
    {
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid date interval format');

        DateInterval::parse(100, 'invalid_format');
    }

    #[\Testo\Test]
    public function testToDurationWithNullEmptyAndEmptyInterval(): void
    {
        $interval = new \DateInterval('PT0S');
        $result = DateInterval::toDuration($interval, nullEmpty: true);

        \Testo\Assert::null($result);
    }

    #[\Testo\Test]
    public function testToDurationWithNullEmptyAndNonEmptyInterval(): void
    {
        $interval = new \DateInterval('PT5S');
        $result = DateInterval::toDuration($interval, nullEmpty: true);

        \Testo\Assert::notNull($result);
        \Testo\Assert::same($result->getSeconds(), 5);
    }

    public static function provideIntervalsForDuration(): iterable
    {
        yield 'zero' => [CarbonInterval::seconds(0)];
        yield 'seconds' => [CarbonInterval::seconds(30)];
        yield 'fraction' => [CarbonInterval::seconds(30)->microseconds(123456)];
        yield 'hours minutes' => [CarbonInterval::create(0, 0, 0, 0, 25, 61, 59, 999999)];
        yield 'inverted' => [CarbonInterval::seconds(5)->microseconds(250)->invert()];
        yield 'inverted without fraction' => [CarbonInterval::minutes(2)->invert()];
        yield 'huge hours' => [CarbonInterval::hours(1_000_000)->seconds(7)->microseconds(3)];
        yield 'native' => [new \DateInterval('PT1H2M3S')];
        yield 'native fraction' => [\DateInterval::createFromDateString('3 seconds + 7 microseconds')];
        yield 'days' => [CarbonInterval::days(3)->hours(2)];
        yield 'months' => [CarbonInterval::months(1)];
        yield 'diff' => [CarbonInterval::diff('2026-01-01 00:00:00', '2026-01-01 05:06:07.5')];
        yield 'negative seconds' => [CarbonInterval::seconds(-5)];
        yield 'mixed signs' => [CarbonInterval::seconds(-5)->microseconds(250000)];
        yield 'fraction over one second' => [CarbonInterval::milliseconds(1500)];

        $random = new \Random\Randomizer(new \Random\Engine\Mt19937(42));
        for ($i = 0; $i < 50; ++$i) {
            $interval = CarbonInterval::create(0, 0, 0, 0, $random->getInt(0, 100), $random->getInt(0, 59), $random->getInt(0, 59), $random->getInt(0, 999999));
            yield "random $i" => [$random->getInt(0, 1) === 1 ? $interval->invert() : $interval];
        }
    }

    #[\Testo\Data\DataProvider('provideIntervalsForDuration')]
    #[\Testo\Test]
    public function testToDurationSameAsCarbonTotal(\DateInterval $interval): void
    {
        $parsed = DateInterval::parse($interval);

        $result = DateInterval::toDuration($interval);

        \Testo\Assert::same($result->getSeconds(), (int) $parsed->totalSeconds);
        \Testo\Assert::same($result->getNanos(), $parsed->microseconds * 1000);
    }

    #[\Testo\Test]
    public function testToDurationWithNull(): void
    {
        $result = DateInterval::toDuration(null);

        \Testo\Assert::null($result);
    }

    #[\Testo\Test]
    public function testParseOrNullReturnsNullForNull(): void
    {
        \Testo\Assert::null(DateInterval::parseOrNull(null));
    }

    #[\Testo\Test]
    public function testParseOrNullReturnsIntervalForValue(): void
    {
        $result = DateInterval::parseOrNull(5, DateInterval::FORMAT_SECONDS);

        \Testo\Assert::instanceOf($result, \Carbon\CarbonInterval::class);
    }

    #[\Testo\Test]
    public function testAssertReturnsTrueForString(): void
    {
        \Testo\Assert::true(DateInterval::assert('PT5S'));
    }

    #[\Testo\Test]
    public function testAssertReturnsTrueForInt(): void
    {
        \Testo\Assert::true(DateInterval::assert(5));
    }

    #[\Testo\Test]
    public function testAssertReturnsTrueForFloat(): void
    {
        \Testo\Assert::true(DateInterval::assert(1.5));
    }

    #[\Testo\Test]
    public function testAssertReturnsTrueForDateInterval(): void
    {
        \Testo\Assert::true(DateInterval::assert(new \DateInterval('PT5S')));
    }

    #[\Testo\Test]
    public function testAssertReturnsFalseForNull(): void
    {
        \Testo\Assert::false(DateInterval::assert(null));
    }

    #[\Testo\Test]
    public function testAssertReturnsFalseForArray(): void
    {
        \Testo\Assert::false(DateInterval::assert([]));
    }

    #[\Testo\Data\DataProvider('provideIso8601DurationFormats')]
    #[\Testo\Test]
    public function testParseDetectsIso8601FormatCorrectly(string $interval, bool $shouldBeIso8601): void
    {
        // Arrange
        $reflection = new \ReflectionClass(DateInterval::class);
        $method = $reflection->getMethod('isIso8601DurationFormat');

        // Act
        $result = $method->invoke(null, $interval);

        // Assert
        \Testo\Assert::same($result, $shouldBeIso8601, \sprintf(
            'String "%s" should %s recognized as ISO 8601 duration format',
            $interval,
            $shouldBeIso8601 ? 'be' : 'NOT be',
        ));
    }

    public static function provideCarbonDateIntervalDifferences(): \Generator
    {
        // Cases where Carbon and DateInterval parse the same string differently
        // Format: [interval string, expected warning]

        // P2M: Carbon parses as 2 minutes, DateInterval as 2 months
        yield 'P2M - ambiguous months/minutes' => ['P2M', true];

        // Cases that should NOT trigger warning (identical parsing)
        yield 'PT2M - explicit minutes with T' => ['PT2M', false];
        yield 'P1Y - explicit years' => ['P1Y', false];
        yield 'P2D - explicit days' => ['P2D', false];
        yield 'PT5S - explicit seconds' => ['PT5S', false];
    }

    #[\Testo\Data\DataProvider('provideCarbonDateIntervalDifferences')]
    #[\Testo\Test]
    public function testParseTriggersWarningWhenCarbonAndDateIntervalDiffer(
        string $interval,
        bool $shouldTriggerWarning,
    ): void {
        // Arrange
        $warningTriggered = false;
        $warningMessage = '';

        \set_error_handler(static function (int $errno, string $errstr) use (&$warningTriggered, &$warningMessage): bool {
            if ($errno === \E_USER_WARNING && \str_contains($errstr, 'Ambiguous duration')) {
                $warningTriggered = true;
                $warningMessage = $errstr;
                return true;
            }
            return false;
        });

        // Act
        try {
            $result = DateInterval::parse($interval);
        } finally {
            \restore_error_handler();
        }

        // Assert
        \Testo\Assert::instanceOf($result, \Carbon\CarbonInterval::class);

        if ($shouldTriggerWarning) {
            \Testo\Assert::true($warningTriggered, \sprintf('Expected warning for interval "%s" but none was triggered', $interval));
            \Testo\Assert::string($warningMessage)->contains('Ambiguous duration', 'Warning message should mention ambiguous duration')->contains(\sprintf('"%s"', $interval), 'Warning message should contain the interval value')->contains('Carbon and DateInterval parse it differently', 'Warning message should explain the issue');
        } else {
            \Testo\Assert::false($warningTriggered, \sprintf(
                'Did not expect warning for interval "%s" but one was triggered: %s',
                $interval,
                $warningMessage,
            ));
        }
    }

    public static function provideNonIso8601FormatsNoWarning(): \Generator
    {
        // Natural language formats that Carbon accepts but aren't ISO 8601
        // These should NOT trigger warnings because they don't match ISO 8601 format
        yield 'natural language - 2 days' => ['2 days'];
        yield 'natural language - 1 hour' => ['1 hour'];
        yield 'natural language - 30 minutes' => ['30 minutes'];
    }

    #[\Testo\Data\DataProvider('provideNonIso8601FormatsNoWarning')]
    #[\Testo\Test]
    public function testParseDoesNotTriggerWarningForNonIso8601Formats(string $interval): void
    {
        // Arrange
        $warningTriggered = false;

        \set_error_handler(static function (int $errno, string $errstr) use (&$warningTriggered): bool {
            if ($errno === \E_USER_WARNING && \str_contains($errstr, 'Ambiguous duration')) {
                $warningTriggered = true;
                return true;
            }
            return false;
        });

        // Act
        try {
            $result = DateInterval::parse($interval);
        } finally {
            \restore_error_handler();
        }

        // Assert
        \Testo\Assert::instanceOf($result, \Carbon\CarbonInterval::class);
        \Testo\Assert::false($warningTriggered, \sprintf(
            'Non-ISO 8601 format "%s" should not trigger DateInterval comparison warning',
            $interval,
        ));
    }
}
