<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Carbon\CarbonInterval;
use Google\Protobuf\Duration;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\DateIntervalType;
use Temporal\Internal\Marshaller\Type\NullableType;
use Temporal\Internal\Support\DateInterval;

#[\Testo\Codecov\Covers(DateIntervalType::class)]
final class DateIntervalTypeTestCase
{
    #[\Testo\Test]
    public function testMatchDateInterval(): void
    {
        $type = $this->createReflectionNamedType(\DateInterval::class, false);
        \Testo\Assert::true(DateIntervalType::match($type));
    }

    #[\Testo\Test]
    public function testMatchCarbonInterval(): void
    {
        $type = $this->createReflectionNamedType(CarbonInterval::class, false);
        \Testo\Assert::true(DateIntervalType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForBuiltin(): void
    {
        $type = $this->createReflectionNamedType('int', true);
        \Testo\Assert::false(DateIntervalType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForNonDateInterval(): void
    {
        $type = $this->createReflectionNamedType(\stdClass::class, false);
        \Testo\Assert::false(DateIntervalType::match($type));
    }

    #[\Testo\Test]
    public function testSerializeNanoseconds(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_NANOSECONDS);

        $interval = CarbonInterval::seconds(5);
        $result = $type->serialize($interval);

        \Testo\Assert::int($result);
        \Testo\Assert::same($result, 5_000_000_000);
    }

    public static function provideIntervalsForNanoseconds(): iterable
    {
        yield 'zero' => [CarbonInterval::seconds(0)];
        yield 'seconds' => [CarbonInterval::seconds(30)];
        yield 'fraction' => [CarbonInterval::seconds(30)->microseconds(123456)];
        yield 'hours minutes' => [CarbonInterval::create(0, 0, 0, 0, 25, 61, 59, 999999)];
        yield 'inverted' => [CarbonInterval::seconds(5)->microseconds(250)->invert()];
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
            yield "random $i" => [
                CarbonInterval::create(0, 0, 0, 0, $random->getInt(0, 100), $random->getInt(0, 59), $random->getInt(0, 59), $random->getInt(0, 999999)),
            ];
        }
    }

    #[\Testo\Data\DataProvider('provideIntervalsForNanoseconds')]
    #[\Testo\Test]
    public function testSerializeNanosecondsSameAsCarbonTotal(\DateInterval $interval): void
    {
        $type = new DateIntervalType(\JMac\Testing\Double::for(MarshallerInterface::class), DateInterval::FORMAT_NANOSECONDS);
        $expected = (int) \round(DateInterval::parse($interval)->totalMicroseconds * 1000);

        \Testo\Assert::same($type->serialize($interval), $expected);
    }

    #[\Testo\Test]
    public function testSerializeSeconds(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_SECONDS);

        $interval = CarbonInterval::minutes(2);
        $result = $type->serialize($interval);

        \Testo\Assert::same($result, 120);
    }

    #[\Testo\Test]
    public function testSerializeMilliseconds(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_MILLISECONDS);

        $interval = CarbonInterval::seconds(3);
        $result = $type->serialize($interval);

        \Testo\Assert::same($result, 3000);
    }

    #[\Testo\Test]
    public function testSerializeMicroseconds(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_MICROSECONDS);

        $interval = CarbonInterval::seconds(1);
        $result = $type->serialize($interval);

        \Testo\Assert::same($result, 1_000_000);
    }

    #[\Testo\Test]
    public function testSerializeMinutes(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_MINUTES);

        $interval = CarbonInterval::hours(1);
        $result = $type->serialize($interval);

        \Testo\Assert::same($result, 60);
    }

    #[\Testo\Test]
    public function testSerializeHours(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_HOURS);

        $interval = CarbonInterval::days(1);
        $result = $type->serialize($interval);

        \Testo\Assert::same($result, 24);
    }

    #[\Testo\Test]
    public function testSerializeDays(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_DAYS);

        $interval = CarbonInterval::weeks(1);
        $result = $type->serialize($interval);

        \Testo\Assert::same($result, 7);
    }

    #[\Testo\Test]
    public function testSerializeWeeks(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_WEEKS);

        $interval = CarbonInterval::weeks(2);
        $result = $type->serialize($interval);

        \Testo\Assert::same($result, 2);
    }

    #[\Testo\Test]
    public function testSerializeDurationFromDateInterval(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, Duration::class);

        $interval = new \DateInterval('PT10S');
        $result = $type->serialize($interval);

        \Testo\Assert::instanceOf($result, Duration::class);
        \Testo\Assert::same($result->getSeconds(), 10);
    }

    #[\Testo\Test]
    public function testSerializeDurationFromCarbonInterval(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, Duration::class);

        $interval = CarbonInterval::seconds(30)->microseconds(500000);
        $result = $type->serialize($interval);

        \Testo\Assert::instanceOf($result, Duration::class);
        \Testo\Assert::same($result->getSeconds(), 30);
        \Testo\Assert::same($result->getNanos(), 500000000);
    }

    #[\Testo\Test]
    public function testSerializeDurationFromInt(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, Duration::class);

        $result = $type->serialize(30);

        \Testo\Assert::instanceOf($result, Duration::class);
        \Testo\Assert::same($result->getSeconds(), 30);
        \Testo\Assert::same($result->getNanos(), 0);
    }

    #[\Testo\Test]
    public function testSerializeDurationFromString(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, Duration::class);

        $result = $type->serialize('60');

        \Testo\Assert::instanceOf($result, Duration::class);
        \Testo\Assert::same($result->getSeconds(), 60);
    }

    #[\Testo\Test]
    public function testSerializeDurationFromFloat(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, Duration::class);

        $result = $type->serialize(10.5);

        \Testo\Assert::instanceOf($result, Duration::class);
        \Testo\Assert::same($result->getSeconds(), 10);
        \Testo\Assert::same($result->getNanos(), 500000000);
    }

    public static function provideFloatSeconds(): iterable
    {
        yield 'binary fraction below the decimal value' => [8.2, 8, 200_000_000];
        yield 'fraction of nanoseconds' => [1.0000005, 1, 500];
        yield 'rounds up to the next second' => [1.9999999999, 2, 0];
        yield 'negative' => [-1.5, -1, -500_000_000];
        yield 'more seconds than nanoseconds fit in an integer' => [10_000_000_000.5, 10_000_000_000, 500_000_000];
    }

    #[\Testo\Data\DataProvider('provideFloatSeconds')]
    #[\Testo\Test]
    public function testSerializeDurationFromFloatKeepsNanoseconds(float $value, int $seconds, int $nanos): void
    {
        $type = new DateIntervalType(\JMac\Testing\Double::for(MarshallerInterface::class), Duration::class);

        $result = $type->serialize($value);

        \Testo\Assert::same([$result->getSeconds(), $result->getNanos()], [$seconds, $nanos]);
    }

    #[\Testo\Test]
    public function testSerializeDurationFromInvalidTypeThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, Duration::class);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid value type.');

        $type->serialize(null);
    }

    #[\Testo\Test]
    public function testSerializeYears(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_YEARS);

        $interval = CarbonInterval::years(3);
        $result = $type->serialize($interval);

        \Testo\Assert::same($result, 3);
    }

    #[\Testo\Test]
    public function testSerializeMonths(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_MONTHS);

        $interval = CarbonInterval::years(1);
        $result = $type->serialize($interval);

        \Testo\Assert::same($result, 12);
    }

    #[\Testo\Test]
    public function testParse(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateIntervalType($marshaller, DateInterval::FORMAT_SECONDS);

        $result = $type->parse(60, null);

        \Testo\Assert::instanceOf($result, CarbonInterval::class);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForBuiltinType(): void
    {
        $property = $this->createPropertyWithType('int', true, false);
        \Testo\Assert::null(DateIntervalType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonDateInterval(): void
    {
        $property = $this->createPropertyWithType(\stdClass::class, false, false);
        \Testo\Assert::null(DateIntervalType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleForNonNullable(): void
    {
        $property = $this->createPropertyWithType(\DateInterval::class, false, false);

        $rule = DateIntervalType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, DateIntervalType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleForNullable(): void
    {
        $property = $this->createPropertyWithType(\DateInterval::class, false, true);

        $rule = DateIntervalType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, NullableType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonReflectionNamedType(): void
    {
        $property = new ReflectionPropertyFake(null);

        \Testo\Assert::null(DateIntervalType::makeRule($property));
    }

    private function createReflectionNamedType(string $name, bool $isBuiltin): \ReflectionNamedType
    {
        $type = \JMac\Testing\Double::for(\ReflectionNamedType::class);
        $type->allows('getName')->returns($name);
        $type->allows('isBuiltin')->returns($isBuiltin);
        return $type;
    }

    private function createPropertyWithType(string $typeName, bool $isBuiltin, bool $allowsNull): \ReflectionProperty
    {
        $type = \JMac\Testing\Double::for(\ReflectionNamedType::class);
        $type->allows('getName')->returns($typeName);
        $type->allows('isBuiltin')->returns($isBuiltin);
        $type->allows('allowsNull')->returns($allowsNull);

        $property = new ReflectionPropertyFake($type);

        return $property;
    }
}
